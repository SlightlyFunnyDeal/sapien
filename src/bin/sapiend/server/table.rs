//! One game: a clock for its room, and the lines to the people in it.

use std::collections::VecDeque;
use std::sync::Arc;

use sapien::host::{ClientMsg, Code, Denial, Hello, Room, ServerMsg, TICK, Tick, Update, Who};
use sapien::sim::SEATS;
use tokio::sync::mpsc::error::TrySendError;
use tokio::sync::mpsc::{Receiver, Sender};
use tokio::sync::oneshot;
use tokio::time::{MissedTickBehavior, interval};

use super::lobby::Lobby;
use super::network::Network;
use super::say;
use super::visits::{Outcome, Visit};

/// Somebody who comes over a line of their own.
#[derive(Debug, Clone, Copy)]
pub(super) struct Comer {
    pub who: Who,
    pub from: Network,
    /// The line's own number.
    pub line: u64,
}

/// What a game hears.
#[derive(Debug)]
pub(super) enum Knock {
    /// Somebody comes over a new line, and says who they are.
    Enter {
        comer: Comer,
        hello: Hello,
        asks: Asks,
        to: Sender<ServerMsg>,
    },
    /// Something was said over the line with this number.
    Said(u64, ClientMsg),
}

/// How somebody comes to a game.
#[derive(Debug)]
pub(super) enum Asks {
    /// They know its code. If it `is_shut` they are only let in if they have a place there
    /// already.
    Code { is_shut: bool },
    /// They want to play with strangers. If it `is_back` they may have a place there
    /// already, and want no other. Whether they are in is said to `is_in`, and they are
    /// not told if they aren't.
    Strangers {
        is_back: bool,
        is_in: oneshot::Sender<bool>,
    },
}

/// The way to somebody. Once it is dropped, or they are gone, the line is closed.
#[derive(Debug)]
pub(super) struct Line {
    comer: Comer,
    to: Sender<ServerMsg>,
    /// What they are too slow for just now, oldest first.
    waits: VecDeque<ServerMsg>,
}

impl Line {
    pub const fn new(comer: Comer, to: Sender<ServerMsg>) -> Self {
        Self {
            comer,
            to,
            waits: VecDeque::new(),
        }
    }

    /// Says this, or keeps it until they have caught up. Of several ticks they then see
    /// the last, and hear of everything that happened. Of several lists of who waits they
    /// see the last too.
    pub fn tell(&mut self, message: ServerMsg) {
        self.catch_up();
        // They may read on at any moment, and nothing may overtake what waits.
        let message = if self.waits.is_empty() {
            match self.to.try_send(message) {
                Err(TrySendError::Full(message)) => message,
                _ => return,
            }
        } else {
            message
        };
        match (self.waits.back_mut(), message) {
            // What was said is worth nothing once it is late.
            (_, ServerMsg::Said(..)) => {}
            (Some(ServerMsg::Tick(before)), ServerMsg::Tick(now)) => follow(before, *now),
            (Some(ServerMsg::Begin(begin)), ServerMsg::Tick(now)) => follow(&mut begin.now, *now),
            (Some(before @ ServerMsg::Waiting(_)), now @ ServerMsg::Waiting(_)) => *before = now,
            (_, message) => self.waits.push_back(message),
        }
    }

    /// Closes it, and says why. That has to arrive, or they would come again, so it is
    /// waited for however slow they are, after everything they haven't heard.
    pub fn close(self, why: Denial) {
        let last = async move {
            for message in self.waits.into_iter().chain([ServerMsg::Denied(why)]) {
                // Whoever is gone needs no reason.
                let _ = self.to.send(message).await;
            }
        };
        tokio::spawn(last);
    }

    /// Tries again to say what waits.
    pub fn catch_up(&mut self) {
        while let Some(message) = self.waits.pop_front() {
            if let Err(TrySendError::Full(message)) = self.to.try_send(message) {
                self.waits.push_front(message);
                return;
            }
        }
    }
}

/// Puts the tick `now` in the place of the one `before`, and has it say what happened and
/// what people said in both.
fn follow(before: &mut Tick, now: Tick) {
    let Update { events, said, view } = now.update;
    before.update.events.extend(events);
    before.update.said.extend(said);
    before.update.view = view;
    (before.lag, before.names) = (now.lag, now.names);
}

/// A room and the lines into it, of which everybody has one at most.
#[derive(Debug)]
struct Table {
    code: Code,
    lobby: Arc<Lobby>,
    room: Room,
    lines: Vec<Line>,
}

impl Table {
    /// Writes down what became of somebody who came.
    fn note(&self, comer: Comer, outcome: Outcome) {
        let code = Some(self.code);
        self.lobby.note(Visit {
            code,
            outcome,
            comer,
        });
    }

    /// Gives somebody a place, if there is one for them. A stranger who gets none is asked
    /// for elsewhere, and there is nothing to tell them.
    fn let_in(&mut self, who: Who, hello: Hello, asks: Asks) -> Option<Result<(), Denial>> {
        let is_known = self.room.knows(who);
        match asks {
            // As for a wrong code, so that nothing is learned from it.
            Asks::Code { is_shut: true } if !is_known => Some(Err(Denial::Busy)),
            Asks::Code { .. } => Some(self.room.enter(who, hello.name, hello.cat)),
            // Nobody waits for the answer any more.
            Asks::Strangers { is_in, .. } if is_in.is_closed() => None,
            Asks::Strangers { is_back, is_in } => {
                let has_place = if is_back {
                    is_known && self.room.enter(who, hello.name, hello.cat).is_ok()
                } else {
                    self.room.welcome(who, hello.cat, hello.opening.mode)
                };
                let _ = is_in.send(has_place);
                has_place.then_some(Ok(()))
            }
        }
    }

    /// Has a line lead to somebody who has got a place, in place of the one they had.
    fn put_through(&mut self, line: Line) {
        let who = line.comer.who;
        if let Some(at) = self.lines.iter().position(|line| line.comer.who == who) {
            self.lines.swap_remove(at).close(Denial::Elsewhere);
        }
        // Once a game is on they are told of it, and that is noted.
        if self.room.people().is_none() {
            self.note(line.comer, Outcome::Waits);
        }
        self.lines.push(line);
    }

    fn hear(&mut self, knock: Knock) {
        match knock {
            Knock::Enter {
                comer,
                hello,
                asks,
                to,
            } => {
                let line = Line::new(comer, to);
                match self.let_in(comer.who, hello, asks) {
                    Some(Ok(())) => self.put_through(line),
                    Some(Err(denial)) => {
                        self.note(comer, Outcome::Denied(denial.clone()));
                        line.close(denial);
                    }
                    None => {}
                }
            }
            Knock::Said(number, message) => {
                let line = self.lines.iter().find(|line| line.comer.line == number);
                if let Some(line) = line {
                    self.room.hear(line.comer.who, &message);
                }
            }
        }
    }

    /// Lets a tick's time pass.
    fn tick(&mut self) {
        let gone = self.lines.extract_if(.., |line| line.to.is_closed());
        gone.for_each(|line| self.room.lose(line.comer.who));
        for (who, message) in self.room.tick() {
            let Some(at) = self.lines.iter().position(|line| line.comer.who == who) else {
                continue;
            };
            if let ServerMsg::Begin(begin) = &message {
                let suit = begin.now.update.view.colony.cats[0].suit;
                self.note(self.lines[at].comer, Outcome::Plays(suit));
            }
            self.lines[at].tell(message);
        }
        self.lines.iter_mut().for_each(Line::catch_up);
        self.lines.retain(|line| self.room.is_here(line.comer.who));
    }
}

/// Runs one game after another until nobody wants the next, or until the server closes and
/// none is on. Whoever is still there then is told, or they would come again and again.
pub(super) async fn run(code: Code, room: Room, mut knocks: Receiver<Knock>, lobby: Arc<Lobby>) {
    let mut table = Table {
        code,
        lobby,
        room,
        lines: Vec::new(),
    };
    let mut people = None;
    let mut clock = interval(TICK);
    // After a stall it goes on from there, and doesn't rush through what it missed.
    clock.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let why = loop {
        if table.room.is_done() {
            say(format_args!("{code}: nobody plays there, and it is closed"));
            break Denial::NoSuchGame;
        }
        tokio::select! {
            Some(knock) = knocks.recv() => {
                table.hear(knock);
                continue;
            }
            _ = clock.tick() => table.tick(),
        }
        let now = table.room.people();
        if let Some(seats) = now.filter(|_| now != people) {
            say(format_args!("{code}: {}", seated(seats)));
        }
        people = now;
        if people.is_none() && table.lobby.is_closing() {
            break Denial::Closing;
        }
        if table.room.is_over() {
            // The next one may not be guessed either.
            let seed = getrandom::u64();
            if let Some(game) = table.room.again(seed.unwrap_or_default()) {
                say(format_args!("{code}: it is over"));
                table.lobby.keep(code, game).await;
            }
            if let Err(error) = seed {
                say(format_args!("{code}: there can't be another: {error}"));
                break Denial::NoSuchGame;
            }
        }
    };
    for line in table.lines {
        line.close(why.clone());
    }
}

/// Who plays from which seat, for the log.
fn seated(people: [bool; SEATS]) -> String {
    let who = people.map(|is_person| if is_person { "person" } else { "bot" });
    who.join(", ")
}
