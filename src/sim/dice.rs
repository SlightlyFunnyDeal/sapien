//! The game's randomness.

use std::fmt;

use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::{Rng, SeedableRng};

/// One way the game uses chance. Each is a stream of its own, so a change to
/// one leaves the others as they were.
#[derive(Clone, PartialEq, Eq)]
pub(in crate::sim) struct Dice(ChaCha8Rng);

/// Shows how far the stream has got, which the generator's own `Debug` hides.
impl fmt::Debug for Dice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self(stream) = self;
        f.debug_tuple("Dice").field(&stream.get_word_pos()).finish()
    }
}

/// What a chance is out of.
pub(in crate::sim) const MILLE: i32 = 1000;

impl Dice {
    /// Stream `number` of the game's seed.
    pub fn new(seed: u64, number: u64) -> Self {
        let mut dice = ChaCha8Rng::seed_from_u64(seed);
        dice.set_stream(number);
        Self(dice)
    }

    /// A number from 0 up to and not including `sides`, or 0 with no sides.
    pub fn roll(&mut self, sides: usize) -> usize {
        // 64 bits over a handful of sides: the lean to low numbers is nothing.
        (self.0.next_u64() % sides.max(1) as u64) as usize
    }

    /// Whether something with this chance, in per mille, happens.
    pub fn happens(&mut self, chance: i32) -> bool {
        (self.roll(MILLE as usize) as i32) < chance
    }

    /// One of `choices`, or nothing when there are none.
    pub fn pick<T: Copy>(&mut self, choices: &[T]) -> Option<T> {
        choices.get(self.roll(choices.len())).copied()
    }

    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        for last in (1..items.len()).rev() {
            items.swap(last, self.roll(last + 1));
        }
    }
}

/// What the game leaves to chance, a stream of the seed for each use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::sim) struct Chance {
    pub order: Dice,
    pub luck: Dice,
    pub map: Dice,
    pub prices: Dice,
    pub milk_bar: Dice,
    pub richness: Dice,
    pub sales: Dice,
    /// What race each bot is.
    pub races: Dice,
    pub unrest: Dice,
    pub uprising: Dice,
    pub events: Dice,
    pub incidents: Dice,
    pub beacon: Dice,
    pub mind: Dice,
    pub worlds: Dice,
}

impl Chance {
    pub fn new(seed: u64) -> Self {
        let stream = |number| Dice::new(seed, number);
        Self {
            order: stream(1),
            luck: stream(2),
            map: stream(3),
            prices: stream(4),
            milk_bar: stream(5),
            richness: stream(6),
            sales: stream(7),
            races: stream(8),
            unrest: stream(9),
            uprising: stream(10),
            events: stream(11),
            incidents: stream(12),
            beacon: stream(13),
            mind: stream(14),
            worlds: stream(15),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dice_show_how_far_they_have_got() {
        let mut dice = Dice::new(7, 1);
        let fresh = format!("{dice:?}");
        dice.roll(6);
        assert_ne!(format!("{dice:?}"), fresh);
    }
}
