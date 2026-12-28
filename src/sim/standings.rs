//! What everybody reads, and whom it waits for: the summary between rounds, the report on
//! an uprising, a flight, what happens to the colony, and what the plots made.

use super::{Game, Phase, SEATS, Seat, SeatId, Uprising, UprisingStage, View};

/// The people a phase waits for.
#[derive(Debug, Clone, Copy)]
pub(in crate::sim) struct Readers {
    people: usize,
    /// Whether nobody is left who has not gone on from it.
    are_done: bool,
}

impl Readers {
    /// Whether people end the phase. Bots alone let what goes by itself take its time.
    pub const fn skip(self) -> bool {
        self.people > 0 && self.are_done
    }

    /// Counts a tick off what is up until everybody has read it, and returns whether it
    /// stays up. It has a clock only while several people read it.
    pub fn read(self, left: &mut u16) -> bool {
        *left = left.saturating_sub((self.people > 1).into());
        !self.are_done && *left > 0
    }
}

impl Game {
    /// Has `who` play from `seat` from the next tick on. The cat there stays the one it
    /// is, and stands still until it is told to walk. Whoever is new to the seat has read
    /// nothing yet. A seat the game does not have is ignored.
    pub fn seat(&mut self, SeatId(seat): SeatId, who: Seat) {
        let seat = usize::from(seat);
        if seat < SEATS {
            (self.seats[seat], self.walking[seat]) = (who, None);
            self.ready[seat] = false;
        }
    }

    /// Notes who `acted` while the phase waits for everybody, and returns how far they
    /// are. In any other phase nobody is ever done.
    pub(in crate::sim) fn readers(&mut self, acted: [bool; SEATS]) -> Readers {
        if self.phase.waits() {
            for (ready, acted) in self.ready.iter_mut().zip(acted) {
                *ready |= acted;
            }
        }
        let seats = self.seats.iter().zip(self.ready);
        let mut people = seats.filter(|(seat, _)| matches!(seat, Seat::Person(_)));
        Readers {
            people: people.clone().count(),
            are_done: people.all(|(_, is_ready)| is_ready),
        }
    }
}

impl View {
    /// Whether the game waits for a person in `seat` to go on.
    #[must_use]
    pub const fn awaits(&self, SeatId(seat): SeatId) -> bool {
        let seat = seat as usize;
        self.phase.waits() && self.people[seat] && !self.ready[seat]
    }

    /// What is left of the time to read what is up, if several people do.
    #[must_use]
    pub fn reading(&self) -> Option<u16> {
        let people = self.people.iter().filter(|is_person| **is_person);
        let left = self.phase.left_to_read();
        left.filter(|_| people.count() > 1)
    }
}

impl Phase {
    /// How many ticks are left to read what is up, once nothing in it moves by itself any
    /// more. They only go by while several people do.
    #[must_use]
    pub const fn left_to_read(&self) -> Option<u16> {
        match self {
            Self::Standings { left }
            | Self::Happening { scene: 0, left }
            | Self::Uprising(Uprising {
                stage: UprisingStage::Report { left },
                ..
            }) => Some(*left),
            Self::Production(production) => production.reading,
            _ => None,
        }
    }

    /// Whether an event or a harvest has all been shown, and is there only to be read.
    #[must_use]
    pub const fn is_pause(&self) -> bool {
        matches!(self, Self::Happening { .. } | Self::Production(_))
            && self.left_to_read().is_some()
    }

    /// Whether it ends once everybody has gone on from it.
    const fn waits(&self) -> bool {
        match self {
            Self::Arrival(_)
            | Self::Departure(_)
            | Self::Standings { .. }
            | Self::Happening { .. }
            | Self::Production(_) => true,
            Self::Uprising(uprising) => matches!(uprising.stage, UprisingStage::Report { .. }),
            Self::LandRush(_) | Self::Turn(_) | Self::Auction(_) | Self::Over => false,
        }
    }
}
