//! What goes on in a room before its game begins: everybody finds a chair, and changes
//! what is theirs to choose.

use super::{Chair, GONE, Room};
use crate::host::Who;
use crate::host::wire::{Choice, ServerMsg, Sitter, Waiting};
use crate::sim::{Cat, Difficulty, Mode, Race, SeatId, Suit, WorldId};

/// The one after `now`, or before it, round and round.
fn next<T: Copy + PartialEq>(all: &[T], now: T, is_back: bool) -> T {
    let at = all.iter().position(|it| *it == now).unwrap_or(0);
    let by = if is_back { all.len() - 1 } else { 1 };
    all[(at + by) % all.len()]
}

impl Room {
    /// The seat and the cat for somebody new, who asked for `cat`.
    pub(super) fn place(&self, cat: Cat) -> (SeatId, Cat) {
        let is_free = |seat: &SeatId| self.chairs.iter().all(|chair| chair.seat != *seat);
        if let Some(table) = &self.table {
            let seat = SeatId::ALL.into_iter().find(is_free);
            let seat = seat.expect("there are fewer chairs than seats");
            // The cat that sits there stays, and so does its suit, which nobody else has.
            let cats = table.host.view(seat).colony.cats;
            let suit = cats[usize::from(seat.0)].suit;
            return (seat, Cat { suit, ..cat });
        }
        let suits = [cat.suit].into_iter().chain(Suit::ALL);
        let suit = suits.into_iter().find(|suit| !self.is_taken(*suit));
        let suit = suit.unwrap_or(cat.suit);
        (SeatId::FIRST, Cat { suit, ..cat })
    }

    fn is_taken(&self, suit: Suit) -> bool {
        self.chairs.iter().any(|chair| chair.cat.suit == suit)
    }

    /// The next suit nobody has after `now`, which is somebody's, or that one if there is
    /// none.
    fn next_suit(&self, now: Suit, is_back: bool) -> Suit {
        let is_open = |suit: &Suit| *suit == now || !self.is_taken(*suit);
        let open: Vec<_> = Suit::ALL.into_iter().filter(is_open).collect();
        next(&open, now, is_back)
    }

    /// Takes the step somebody asks for, who has the chair `at`. The game's own choices
    /// are for the first of them.
    pub(super) fn choose(&mut self, at: usize, what: Choice, is_back: bool) {
        let Cat { race, suit } = self.chairs[at].cat;
        let other = self.next_suit(suit, is_back);
        let modes = if self.is_open() {
            self.opening.mode.among_strangers()
        } else {
            &Mode::ALL
        };
        let (chair, opening) = (&mut self.chairs[at], &mut self.opening);
        match what {
            Choice::Suit => chair.cat.suit = other,
            Choice::Race => chair.cat.race = next(&Race::ALL, race, is_back),
            Choice::Ready => chair.is_ready = !chair.is_ready,
            _ if at > 0 => return,
            Choice::World => opening.world = next(&WorldId::ALL, opening.world, is_back),
            Choice::Difficulty => {
                opening.difficulty = next(&Difficulty::ALL, opening.difficulty, is_back);
            }
            Choice::Mode => opening.mode = next(modes, opening.mode, is_back),
            Choice::Speed => self.is_quick = !self.is_quick,
        }
        self.is_news = true;
    }

    /// Gives up the chairs of who is gone, and tells the others when anything changed and
    /// what was said. A game with strangers begins when it is time.
    pub(super) fn wait(&mut self) -> Vec<(Who, ServerMsg)> {
        let before = self.chairs.len();
        for chair in self.chairs.iter_mut().filter(|chair| !chair.is_here) {
            chair.silent += 1;
        }
        self.chairs.retain(|chair| chair.silent < GONE);
        let is_due = self.count_down();
        let has_changed = std::mem::take(&mut self.is_news) || self.chairs.len() != before;
        let mut told = if has_changed { self.list() } else { Vec::new() };
        // They are counted as in that list, so it comes first.
        let said = self.chairs.iter_mut().zip(0..);
        let said = said.filter_map(|(chair, at)| {
            let seat = chair.has_seat.then_some(chair.seat);
            Some((at, seat, chair.said.take()?))
        });
        for (at, seat, phrase) in said.collect::<Vec<_>>() {
            told.extend(self.chairs.iter().map(|chair| {
                let seat = seat.map(|seat| seat.counted_from(chair.seat));
                (chair.who, ServerMsg::Said(at, seat, phrase))
            }));
        }
        if is_due {
            self.begin();
        }
        told
    }

    /// Who is there and what is chosen, for each of them.
    fn list(&self) -> Vec<(Who, ServerMsg)> {
        let people: Vec<_> = self.chairs.iter().map(Chair::sitter).collect();
        let told = self.chairs.iter().zip(0..).map(|(chair, you)| {
            let waiting = Waiting {
                code: self.code,
                opening: self.opening,
                is_quick: self.is_quick,
                clock: self.seconds(),
                people: people.clone(),
                you,
            };
            (chair.who, ServerMsg::Waiting(waiting))
        });
        told.collect()
    }
}

impl Chair {
    const fn sitter(&self) -> Sitter {
        Sitter {
            name: self.name,
            cat: self.cat,
            is_ready: self.is_ready,
        }
    }
}
