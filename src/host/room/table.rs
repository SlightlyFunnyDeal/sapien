//! The game that is on in a room: who plays from which seat, and what each of them is
//! told.

use super::{Chair, GONE};
use crate::bots::Temper;
use crate::host::guest::Company;
use crate::host::wire::{ServerMsg, Tick};
use crate::host::{Host, Name, Player, Update, Who, guest};
use crate::sim::{Phase, SEATS, SeatId};

/// After how many turns in a row without a key a bot has the seat.
const MISSED: u8 = 2;

/// The game a room is for.
#[derive(Debug)]
pub(super) struct Table {
    pub host: Host,
    /// Who played when it began.
    pub players: [Player; SEATS],
    /// Whose turn it is, and whether they have done anything in it.
    pub turn: Option<(SeatId, bool)>,
    /// On how many worlds before the one it is on strangers who are gone have lost their
    /// chairs.
    pub worlds: usize,
}

impl Table {
    pub const fn is_over(&self) -> bool {
        matches!(self.host.phase(), Phase::Over)
    }

    /// The round it is in.
    pub fn round(&self) -> u32 {
        self.host.view(SeatId::FIRST).colony.round
    }

    /// The game as whoever has this chair finds it, with what everybody goes by.
    pub fn now(&self, chair: &Chair, names: [Name; SEATS]) -> Box<Tick> {
        let update = Update {
            view: self.host.view(chair.seat),
            events: Vec::new(),
            said: Vec::new(),
        };
        Box::new(chair.guest.tell(chair.seat, names, update))
    }

    /// Has somebody play from their own seat, if a bot does for them.
    pub fn sit(&mut self, chair: &mut Chair) {
        chair.missed = 0;
        if self.host.has_bot(chair.seat) {
            self.host.hand_over(chair.seat, Player::Person(chair.cat));
        }
    }

    /// Has a bot play for somebody, if none does yet.
    fn stand_in(&mut self, seat: SeatId) {
        if !self.host.has_bot(seat) {
            self.host.hand_over(seat, Player::Bot(temper(seat)));
        }
    }

    /// Plays a tick, or two of a bot's turn if `is_quick`, and returns what to tell whoever
    /// is here.
    pub fn play(&mut self, chairs: &mut [Chair], is_quick: bool) -> Vec<(Who, ServerMsg)> {
        for chair in chairs.iter_mut() {
            chair.silent += 1;
            if chair.silent >= GONE {
                chair.is_here = false;
                self.stand_in(chair.seat);
            }
        }
        let said = chairs.iter_mut();
        let said = said.filter_map(|chair| Some((chair.seat, chair.said.take()?)));
        let said = said.collect();
        let names = names(chairs);
        let company = Company { names, said };
        let mut here: Vec<_> = chairs.iter_mut().filter(|chair| chair.is_here).collect();
        if here.is_empty() {
            return Vec::new();
        }
        let guests = here.iter_mut().map(|chair| (chair.seat, &mut chair.guest));
        let told = guest::tick(&mut self.host, &company, guests.collect(), is_quick);
        let told = here.iter().map(|chair| chair.who).zip(told).collect();
        self.count_turns(chairs);
        told
    }

    /// Has a bot play for whoever let too many turns go by.
    fn count_turns(&mut self, chairs: &mut [Chair]) {
        let now = self.host.phase().turn().map(|turn| turn.seat);
        let before = self.turn;
        if before.map(|(seat, _)| seat) == now {
            return;
        }
        self.turn = now.map(|seat| (seat, false));
        let Some((seat, has_acted)) = before else {
            return;
        };
        if let Some(chair) = chairs.iter_mut().find(|chair| chair.seat == seat) {
            chair.missed = if has_acted { 0 } else { chair.missed + 1 };
            if chair.missed >= MISSED {
                self.stand_in(seat);
            }
        }
    }
}

/// Which bot plays from a seat: one of each beside a person who has the first.
#[must_use]
pub const fn temper(seat: SeatId) -> Temper {
    Temper::ALL[(seat.0 as usize + 2) % Temper::ALL.len()]
}

/// What the people in a game go by, each at their seat.
pub(super) fn names(chairs: &[Chair]) -> [Name; SEATS] {
    let mut names = [Name::NONE; SEATS];
    for chair in chairs {
        names[usize::from(chair.seat.0)] = chair.name;
    }
    names
}
