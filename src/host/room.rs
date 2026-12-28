//! A game on a server, and the people in it, who come and go. It has no clock and no line
//! of its own: whoever has both says when a tick passes and who is there.

mod strangers;
mod table;
mod waiting;

pub use table::temper;

use super::wire::{Begin, ClientMsg, Denial, ServerMsg};
use super::{Code, Guest, Host, Kept, Name, Phrase, Player};
use crate::sim::{Cat, Input, Opening, Rules, SEATS, SeatId, TICKS_PER_SECOND, World};
use strangers::CLOCK;
use table::{Table, names};

/// How long somebody may be gone before a bot has their seat, in ticks: 5 seconds.
const GONE: u32 = 5 * TICKS_PER_SECOND;
/// How long a room is kept with nobody in it while a game is on: 10 minutes.
const EMPTY: u32 = 10 * 60 * TICKS_PER_SECOND;
/// The same before its first game: a minute. Whoever made it can be back by then, and
/// nobody can take up many rooms by making them and leaving.
const UNUSED: u32 = 60 * TICKS_PER_SECOND;
/// How long a room is kept in which nobody presses a key, though they are there: half an
/// hour. One person alone could hold up a game for ever otherwise.
const IDLE: u32 = 30 * 60 * TICKS_PER_SECOND;
/// How long somebody who said something has to wait before they can again: 3 seconds.
const HUSH: u32 = 3 * TICKS_PER_SECOND;
/// How many times one person may ask for something in a game. All of it is in the log, and
/// nobody who plays comes near this.
const ASKED: u32 = 50_000;

/// Who somebody is: the SHA-256 of the key they have proven to have.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Who(pub [u8; 32]);

/// Somebody's place in a room, which stays theirs once the game has begun.
#[derive(Debug)]
struct Chair {
    who: Who,
    name: Name,
    cat: Cat,
    /// Whether they said that the game may begin.
    is_ready: bool,
    /// Their seat in the game that is on or was the last, if they are in it.
    seat: SeatId,
    has_seat: bool,
    guest: Guest,
    /// Whether they have a line.
    is_here: bool,
    /// How many ticks have passed since they were last heard, or since they left.
    silent: u32,
    /// How many of their turns in a row ended without a key.
    missed: u8,
    /// How often they have asked for something.
    asked: u32,
    /// What they say to everybody with the next tick, and how many ticks have to pass until
    /// they can say something again.
    said: Option<Phrase>,
    hush: u32,
}

/// Games of up to four people who play them over lines, and of bots, one after another, or
/// a single one with strangers.
///
/// Before one begins people come and go as they like. Once it has, each keeps their seat
/// until it is over. A bot plays there while they are gone, and nothing goes on while
/// everybody is. Then those who are there wait for the next.
#[derive(Debug)]
pub struct Room {
    code: Code,
    opening: Opening,
    /// Whether bots' turns go by at twice the speed.
    is_quick: bool,
    given: Rules,
    seed: u64,
    /// In the order they came.
    chairs: Vec<Chair>,
    table: Option<Table>,
    /// How many games were played to their end here.
    played: u32,
    /// How many ticks are left until a game with strangers begins by itself, or after it
    /// until the room is closed. A room for people who know its code has none.
    clock: Option<u32>,
    /// Whether everybody has to be told again who is there.
    is_news: bool,
    /// What to tell with the next tick, before it.
    outbox: Vec<(Who, ServerMsg)>,
    /// How many ticks in a row nobody was there, and how many nobody pressed a key.
    empty: u32,
    idle: u32,
}

impl Chair {
    /// Says this to everybody with the next tick, unless they have just said something.
    const fn speak(&mut self, phrase: Phrase) {
        if self.hush == 0 {
            (self.said, self.hush) = (Some(phrase), HUSH);
        }
    }
}

impl Room {
    /// A room with nobody in it, for a game that is opened with `opening`, where `given`
    /// are the rules without. The seed decides everything left to chance, so nobody may be
    /// able to guess it.
    #[must_use]
    pub const fn new(code: Code, opening: Opening, given: Rules, seed: u64) -> Self {
        Self {
            code,
            opening,
            is_quick: false,
            given,
            seed,
            chairs: Vec::new(),
            table: None,
            played: 0,
            clock: None,
            is_news: false,
            outbox: Vec::new(),
            empty: 0,
            idle: 0,
        }
    }

    /// The same room, where bots' turns go by at twice the speed if `is_quick`, until
    /// that is changed.
    #[must_use]
    pub const fn hurried(mut self, is_quick: bool) -> Self {
        self.is_quick = is_quick;
        self
    }

    /// Lets somebody in over a new line, who goes by `name`, or back to the seat they
    /// have, with the cat they had there. Whoever comes once the game has begun gets the
    /// first seat a bot has had from the start, with its cat. A suit that is taken is
    /// changed for one that is not. Among strangers only who has a place is let in here,
    /// until the game is over, and [`Self::welcome`] is for the others.
    ///
    /// # Errors
    ///
    /// Returns why they can't come in, if they can't.
    pub fn enter(&mut self, who: Who, name: Name, cat: Cat) -> Result<(), Denial> {
        let is_known = self.knows(who);
        let is_over = self.table.is_none() && self.played > 0;
        if self.is_open() && (is_over || !is_known) {
            return Err(Denial::NoSuchGame);
        }
        if !is_known && self.chairs.len() == SEATS {
            return Err(Denial::Full);
        }
        self.seat(who, name, cat);
        Ok(())
    }

    /// Gives somebody a chair, or the one they have.
    fn seat(&mut self, who: Who, name: Name, cat: Cat) {
        let known = self.chairs.iter().position(|chair| chair.who == who);
        let at = known.unwrap_or_else(|| {
            let (seat, cat) = self.place(cat);
            self.chairs.push(Chair {
                who,
                name,
                cat,
                is_ready: false,
                seat,
                has_seat: self.table.is_some(),
                guest: Guest::default(),
                is_here: true,
                silent: 0,
                missed: 0,
                asked: 0,
                said: None,
                hush: 0,
            });
            self.chairs.len() - 1
        });
        // Strangers never hear what somebody goes by.
        let name = if self.is_open() { Name::NONE } else { name };
        let chair = &mut self.chairs[at];
        (chair.guest, chair.name) = (Guest::default(), name);
        (chair.is_here, chair.silent) = (true, 0);
        if let Some(table) = &mut self.table {
            table.sit(chair);
        }
        self.outbox.extend(self.begun(at));
        (self.is_news, self.idle) = (true, 0);
    }

    /// What tells whoever has the chair `at` that they are in the game that is on, as they
    /// find it.
    fn begun(&self, at: usize) -> Option<(Who, ServerMsg)> {
        let (table, chair) = (self.table.as_ref()?, &self.chairs[at]);
        let begin = Begin {
            code: self.code,
            opening: self.opening,
            nth: self.played,
            is_open: self.is_open(),
            now: table.now(chair, names(&self.chairs)),
        };
        Some((chair.who, ServerMsg::Begin(begin)))
    }

    /// Somebody's line is gone. Their cat stops.
    pub fn lose(&mut self, who: Who) {
        let Some(chair) = self.chairs.iter_mut().find(|chair| chair.who == who) else {
            return;
        };
        (chair.is_here, chair.silent) = (false, 0);
        if let Some(table) = &mut self.table {
            table.host.handle(chair.seat, Input::Walk(None));
        }
    }

    /// Takes in what somebody who is here says.
    pub fn hear(&mut self, who: Who, message: &ClientMsg) {
        let is_theirs = |chair: &Chair| chair.who == who && chair.is_here;
        let Some(at) = self.chairs.iter().position(is_theirs) else {
            return;
        };
        if !matches!(message, ClientMsg::At(_)) {
            self.idle = 0;
        }
        if let ClientMsg::Say(phrase) = *message {
            self.chairs[at].speak(phrase);
        }
        let Some(table) = &mut self.table else {
            match *message {
                ClientMsg::Start if at == 0 && !self.is_open() => self.begin(),
                ClientMsg::Choose { what, is_back } => self.choose(at, what, is_back),
                _ => {}
            }
            return;
        };
        let chair = &mut self.chairs[at];
        if matches!(message, ClientMsg::Input(..)) {
            chair.asked = chair.asked.saturating_add(1);
            if chair.asked > ASKED {
                return;
            }
        }
        chair.silent = 0;
        if *message == ClientMsg::Back {
            table.sit(chair);
        }
        if let (ClientMsg::Input(..), Some((seat, has_acted))) = (message, &mut table.turn) {
            *has_acted |= *seat == chair.seat;
        }
        chair.guest.hear(message, table.host.log().ticks());
    }

    /// Begins the game with who is there, by the order they came in, and bots in the other
    /// seats.
    fn begin(&mut self) {
        let mut players = SeatId::ALL.map(|seat| Player::Bot(temper(seat)));
        for ((chair, seat), player) in self.chairs.iter_mut().zip(SeatId::ALL).zip(&mut players) {
            (chair.seat, chair.has_seat, chair.silent) = (seat, true, 0);
            *player = Player::Person(chair.cat);
        }
        let world = World::of(self.opening.world);
        let host = Host::new(self.opening.rules(&self.given), &world, players, self.seed);
        self.table = Some(Table {
            host,
            players,
            turn: None,
            worlds: 0,
        });
        let here = (0..self.chairs.len()).filter(|at| self.chairs[*at].is_here);
        let told: Vec<_> = here.filter_map(|at| self.begun(at)).collect();
        self.outbox.extend(told);
    }

    /// Lets a tick's time pass, and returns what to tell whom, in this order.
    pub fn tick(&mut self) -> Vec<(Who, ServerMsg)> {
        let mut told = std::mem::take(&mut self.outbox);
        self.empty = if self.is_anybody_here() {
            0
        } else {
            self.empty.saturating_add(1)
        };
        self.idle = self.idle.saturating_add(1);
        for chair in &mut self.chairs {
            chair.hush = chair.hush.saturating_sub(1);
        }
        match &mut self.table {
            None => told.extend(self.wait()),
            Some(table) if self.empty == 0 && !table.is_over() => {
                told.extend(table.play(&mut self.chairs, self.is_quick));
                self.give_up_chairs();
            }
            Some(_) => {}
        }
        told
    }

    fn is_anybody_here(&self) -> bool {
        self.chairs.iter().any(|chair| chair.is_here)
    }

    /// Whether somebody has a place here, with or without a line.
    #[must_use]
    pub fn knows(&self, who: Who) -> bool {
        self.chairs.iter().any(|chair| chair.who == who)
    }

    /// Whether they have a line here. One that nothing was heard from for 5 seconds is
    /// taken to be cut, and whoever has it should close it.
    #[must_use]
    pub fn is_here(&self, who: Who) -> bool {
        self.chairs
            .iter()
            .any(|chair| chair.who == who && chair.is_here)
    }

    /// Which seats people play from just now, once the game has begun.
    #[must_use]
    pub fn people(&self) -> Option<[bool; SEATS]> {
        let players = self.table.as_ref()?.host.players;
        Some(players.map(|player| matches!(player, Player::Person(_))))
    }

    /// Whether the game is over, and [`Self::again`] has not been called since.
    #[must_use]
    pub fn is_over(&self) -> bool {
        self.table.as_ref().is_some_and(Table::is_over)
    }

    /// Takes the game away once it is over, and has everybody wait for another, in the
    /// order they came and with the suit they had. That one is opened as
    /// this one was, unless they change it, and with this seed. Strangers only talk about
    /// this one, for as long as their clock runs again.
    pub fn again(&mut self, seed: u64) -> Option<Kept> {
        let table = self.table.take_if(|table| table.is_over())?;
        for chair in &mut self.chairs {
            chair.guest = Guest::default();
            (chair.is_ready, chair.missed, chair.asked) = (false, 0, 0);
        }
        (self.seed, self.is_news) = (seed, true);
        self.played = self.played.saturating_add(1);
        self.clock = self.clock.map(|_| CLOCK);
        Some(Kept {
            opening: self.opening,
            players: table.players,
            log: table.host.log().clone(),
            mark: table.host.mark(),
        })
    }

    /// Whether the room can go, as nobody was there for a while or nobody pressed a key
    /// for half an hour. The while is 10 minutes in a game, a minute before the first one
    /// and 5 seconds after one. Among strangers it is 5 seconds before it too, and the
    /// room goes when the clock has run after it.
    #[must_use]
    pub const fn is_done(&self) -> bool {
        let most = match (&self.table, self.played) {
            (Some(_), _) => EMPTY,
            (None, 0) if self.clock.is_none() => UNUSED,
            (None, _) => GONE,
        };
        let has_run = self.played > 0 && matches!(self.clock, Some(0));
        has_run || self.empty >= most || self.idle >= IDLE
    }
}
