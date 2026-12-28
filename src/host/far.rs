//! The client's end of a line: it shows a game that is far away as if it were here.

use std::collections::VecDeque;
use std::time::Duration;

use super::wire::{Begin, Choice, ClientMsg, Denial, Hello, Line, News, ServerMsg, Tick, Waiting};
use super::{Code, Name, Phrase, Update};
use crate::sim::{Input, Opening, Rules, SEATS, SeatId, TICKS_PER_SECOND};

/// How many updates may wait to be shown before the game goes faster. One evens out a line
/// that is not quite steady.
const SPARE: usize = 1;
/// How many may wait before all of them are shown at once.
const BEHIND: usize = 10;
/// How long nothing may come from a game that is on before its line is slow.
const SLOW: Duration = Duration::from_secs(1);
/// How many ticks pass at the least from one time it says where it is to the next.
const SAYS_EVERY: u64 = TICKS_PER_SECOND as u64 / 2;

/// How things stand between a client and its server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Contact {
    /// Nothing was heard yet.
    Calling,
    /// They are there.
    On,
    /// The line is cut, for this reason, and tries again by itself.
    Lost(String),
    /// The server won't have them.
    Denied(Denial),
}

/// A game that somebody else runs, for the person who plays it from here.
#[derive(Debug)]
pub struct Far {
    line: Box<dyn Line>,
    /// What to say whenever the line has opened, on one that leads to a server.
    hello: Option<Hello>,
    contact: Contact,
    /// Whether it is a game with strangers, as far as that is known.
    is_open: bool,
    /// How long nothing has come.
    quiet: Duration,
    /// Who waits for the next game to begin, as last heard, until it has.
    room: Option<Waiting>,
    /// Which game of the room it is that was heard of last, and what it was opened with
    /// until that was asked for.
    nth: Option<u32>,
    opening: Option<Opening>,
    names: [Name; SEATS],
    /// What was said in the room and not shown yet, by which of the people there and from
    /// which seat of the game before.
    heard: Vec<(u8, Option<SeatId>, Phrase)>,
    /// What came and was not shown yet, oldest first, each with its lag.
    came: VecDeque<(u8, Update)>,
    /// What they asked for lately, with the tick that was on screen, oldest first.
    said: VecDeque<(u64, Input)>,
    /// The last tick it said it was at.
    told: u64,
}

impl Far {
    /// The game at the other end of `line`, which is on.
    #[must_use]
    pub fn new(line: Box<dyn Line>) -> Self {
        Self {
            line,
            hello: None,
            contact: Contact::On,
            is_open: false,
            quiet: Duration::ZERO,
            room: None,
            nth: None,
            opening: None,
            names: [Name::NONE; SEATS],
            heard: Vec::new(),
            came: VecDeque::new(),
            said: VecDeque::new(),
            told: 0,
        }
    }

    /// A game on the server at the other end of `line`: the one `hello` asks for, and the
    /// same one again after the line was cut. Whoever waits with strangers and has lost
    /// their place by then waits with others.
    #[must_use]
    pub fn join(line: Box<dyn Line>, hello: Hello) -> Self {
        Self {
            hello: Some(hello),
            contact: Contact::Calling,
            is_open: hello.is_open,
            ..Self::new(line)
        }
    }

    /// How things stand with the server.
    #[must_use]
    pub const fn contact(&self) -> &Contact {
        &self.contact
    }

    /// Whether the server won't have them.
    #[must_use]
    pub const fn is_denied(&self) -> bool {
        matches!(self.contact, Contact::Denied(_))
    }

    /// Whether it is a game with strangers, or people wait for one.
    #[must_use]
    pub const fn is_open(&self) -> bool {
        self.is_open
    }

    /// Whether nothing has come for a second, though the line is not known to be cut. In a
    /// game that is on, ticks should.
    #[must_use]
    pub fn is_slow(&self) -> bool {
        self.contact == Contact::On && self.quiet >= SLOW
    }

    /// Who waits for a game to begin, before the first and after each. A line that is cut
    /// doesn't change what was last known of them.
    #[must_use]
    pub const fn room(&self) -> Option<&Waiting> {
        self.room.as_ref()
    }

    /// What a game on a server was opened with, once for each that begins. From then on
    /// [`Self::next`] is about that one.
    pub const fn take_opening(&mut self) -> Option<Opening> {
        self.opening.take()
    }

    /// Whether a game has begun and [`Self::take_opening`] has not been called since.
    #[must_use]
    pub const fn has_begun(&self) -> bool {
        self.opening.is_some()
    }

    /// Whether nothing more is to come of the game that was on: the next one has begun, or
    /// people wait for it.
    #[must_use]
    pub fn is_done(&self) -> bool {
        self.has_begun() || self.room.is_some() && self.came.is_empty()
    }

    /// The game's code, if it has one that is known.
    #[must_use]
    pub fn code(&self) -> Option<Code> {
        self.hello.as_ref()?.code
    }

    /// What the people in the game go by, each at their seat, with this player's as the
    /// first. A bot has no name.
    #[must_use]
    pub const fn names(&self) -> [Name; SEATS] {
        self.names
    }

    /// Asks for the next value of something that is chosen before the game, or for the one
    /// before. What it comes to is in [`Self::room`] once the server has answered.
    pub fn choose(&mut self, what: Choice, is_back: bool) {
        self.line.send(ClientMsg::Choose { what, is_back });
    }

    /// Has the game begin with who is there.
    pub fn start(&mut self) {
        self.line.send(ClientMsg::Start);
    }

    /// Takes the seat back from a bot.
    pub fn back(&mut self) {
        self.line.send(ClientMsg::Back);
    }

    /// Says something to everybody. They hear it, and so does this player, once the server
    /// has told of it.
    pub fn speak(&mut self, phrase: Phrase) {
        self.line.send(ClientMsg::Say(phrase));
    }

    /// What was said in [`Self::room`] since this was last asked, each by the one of the
    /// people there who has that number, and had that seat in the game before if they
    /// were in it.
    pub fn take_heard(&mut self) -> Vec<(u8, Option<SeatId>, Phrase)> {
        std::mem::take(&mut self.heard)
    }

    /// Asks for something while the tick `at` is on screen.
    pub fn say(&mut self, input: Input, at: u64) {
        self.line.send(ClientMsg::Input(input, at));
        self.said.push_back((at, input));
    }

    /// Lets this much time pass, and takes in what has come.
    pub fn pass(&mut self, elapsed: Duration) {
        self.line.pass(elapsed);
        self.quiet += elapsed;
        while let Some(news) = self.line.poll() {
            match news {
                News::Open => {
                    if let Some(hello) = self.hello {
                        self.line.send(ClientMsg::Hello(hello));
                    }
                }
                News::Said(message) => {
                    self.quiet = Duration::ZERO;
                    self.hear(message);
                }
                News::Lost(why) => self.contact = Contact::Lost(why),
            }
        }
    }

    fn hear(&mut self, message: ServerMsg) {
        match message {
            ServerMsg::Denied(denial) => self.contact = Contact::Denied(denial),
            // One that can't be true has nothing to show.
            ServerMsg::Waiting(waiting) if !waiting.is_sound() => {}
            ServerMsg::Waiting(waiting) => {
                self.remember(waiting.code);
                self.contact = Contact::On;
                self.room = Some(waiting);
            }
            ServerMsg::Begin(Begin {
                code,
                opening,
                nth,
                is_open,
                now,
            }) => {
                self.remember(code);
                // From here on it is this game or none.
                if let Some(hello) = &mut self.hello {
                    hello.is_open = false;
                }
                (self.contact, self.is_open) = (Contact::On, is_open);
                self.room = None;
                // It is the same one if only the line was cut.
                if self.nth.replace(nth) != Some(nth) {
                    self.opening = Some(opening);
                }
                // What was asked for before has been forgotten there too.
                self.said.clear();
                self.came.clear();
                // Another game counts its ticks from the first.
                self.told = 0;
                self.take(*now);
            }
            ServerMsg::Tick(tick) => self.take(*tick),
            ServerMsg::Said(who, seat, phrase) => {
                let people = self.room.as_ref().map_or(0, |room| room.people.len());
                if usize::from(who) < people {
                    self.heard.push((who, seat, phrase));
                }
            }
        }
    }

    fn take(&mut self, Tick { lag, names, update }: Tick) {
        self.names = names;
        self.came.push_back((lag, update));
    }

    /// Asks for the game with this code from now on, so that whoever made it comes back to
    /// it and doesn't make another.
    fn remember(&mut self, code: Code) {
        if let Some(hello) = &mut self.hello {
            hello.code = Some(code);
        }
    }

    /// How fast to go, where 1 is a tick's time for each update: a tenth faster for each
    /// one that waits and needn't.
    #[must_use]
    pub fn pace(&self) -> f32 {
        1.0 + 0.1 * self.came.len().saturating_sub(SPARE) as f32
    }

    /// The next update as it is to be shown, if one has come. When far too many wait it is
    /// all of them, for whoever follows what happens, and only the last is seen.
    pub fn next(&mut self, rules: &Rules) -> Vec<Update> {
        let waiting = self.came.len();
        let due = if waiting > BEHIND {
            waiting
        } else {
            waiting.min(1)
        };
        let due: Vec<_> = self.came.drain(..due).collect();
        if let Some((_, last)) = due.last()
            && last.view.tick >= self.told + SAYS_EVERY
        {
            self.told = last.view.tick;
            self.line.send(ClientMsg::At(self.told));
        }
        let shown = due.into_iter();
        shown
            .map(|(lag, update)| self.ahead(lag, update, rules))
            .collect()
    }

    /// Shows their own cat where it will be once all they asked for has been played.
    fn ahead(&mut self, lag: u8, mut update: Update, rules: &Rules) -> Update {
        let tick = update.view.tick;
        let first = tick.saturating_sub(lag.into());
        while self.said.pop_front_if(|(at, _)| *at < first).is_some() {}
        for at in first..tick {
            let then = self.said.iter().filter(|(when, _)| *when == at);
            update.view.foresee(then.map(|(_, input)| *input), rules);
        }
        update
    }
}
