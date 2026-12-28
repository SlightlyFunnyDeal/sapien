//! A room for people who don't know each other. It has a clock, by which its one game
//! begins and the room is closed after it, and nobody there has a name.

use super::{Room, Who};
use crate::host::Name;
use crate::sim::{Cat, Mode, Phase, SEATS, TICKS_PER_SECOND};

/// How long the first who comes waits for others at the most, and how long everybody can
/// still talk after the game, in ticks: 45 seconds.
pub(super) const CLOCK: u32 = 45 * TICKS_PER_SECOND;
/// The last round on each world in which a stranger can still get a bot's seat.
const LATE: u32 = 2;

impl Room {
    /// The same room, for people who don't know each other. Its game begins 45 seconds from
    /// now, or before that with four people or once two or three are all ready. There is
    /// no other after it, and nobody is told what the others go by.
    #[must_use]
    pub const fn among_strangers(mut self) -> Self {
        self.clock = Some(CLOCK);
        self
    }

    /// Whether it is for people who don't know each other.
    pub(super) const fn is_open(&self) -> bool {
        self.clock.is_some()
    }

    /// Lets a stranger in over a new line, if the game has not begun or is in the first two
    /// rounds on a world, somebody is there and there is a chair. Whoever has left the game
    /// that is on wants another, and gets none here, and so does whoever `wants` a mode this
    /// room can't be in. Returns whether they are in.
    pub fn welcome(&mut self, who: Who, cat: Cat, wants: Mode) -> bool {
        let is_wanted = self.opening.mode.among_strangers().contains(&wants);
        let has_place =
            self.chairs.is_empty() || self.chairs.len() < SEATS && self.is_anybody_here();
        let is_early = match &self.table {
            None => self.played == 0,
            Some(table) => !self.knows(who) && table.round() <= LATE,
        };
        let is_welcome = self.is_open() && is_wanted && has_place && is_early;
        if is_welcome {
            self.seat(who, Name::NONE, cat);
        }
        is_welcome
    }

    /// As the first land rush on another world begins, takes the chairs of strangers who are
    /// gone, for others who come.
    pub(super) fn give_up_chairs(&mut self) {
        let is_open = self.is_open();
        let Some(table) = self.table.as_mut().filter(|_| is_open) else {
            return;
        };
        let worlds = table.host.journey().done.len();
        let has_begun = matches!(table.host.phase(), Phase::LandRush(_));
        if has_begun && worlds > table.worlds {
            table.worlds = worlds;
            self.chairs
                .retain(|chair| chair.is_here || !table.host.has_bot(chair.seat));
        }
    }

    /// Lets a tick's time pass on the clock, if there is one, and returns whether the game
    /// begins now.
    pub(super) fn count_down(&mut self) -> bool {
        let Some(clock) = &mut self.clock else {
            return false;
        };
        *clock = clock.saturating_sub(1);
        self.is_news |= clock.is_multiple_of(TICKS_PER_SECOND);
        let count = self.chairs.len();
        let are_ready = count > 1 && self.chairs.iter().all(|chair| chair.is_ready);
        let is_due = *clock == 0 || count == SEATS || are_ready;
        is_due && self.played == 0 && self.is_anybody_here()
    }

    /// The seconds left on the clock, if there is one, the one that runs included.
    pub(super) fn seconds(&self) -> Option<u8> {
        let clock = self.clock?.div_ceil(TICKS_PER_SECOND);
        Some(clock.min(u8::MAX.into()) as u8)
    }
}
