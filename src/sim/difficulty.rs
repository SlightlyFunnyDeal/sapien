//! How hard the bots play, and what a game is opened with.

use std::num::NonZeroU16;

use serde::{Deserialize, Serialize};

use super::mode::Mode;
use super::rules::Rules;
use super::world::WorldId;

/// How sharply the bots play. Standard is the bots' own numbers in the rules;
/// the others put theirs in place of a few of them.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Difficulty {
    /// Slower to look and to react, vaguer about prices, and less careful
    /// with its money.
    Lenient,
    /// The bots' own numbers.
    #[default]
    Standard,
    /// Quicker, sharper about prices, and more careful with its money.
    Ruthless,
}

impl Difficulty {
    /// Every difficulty, easiest first.
    pub const ALL: [Self; 3] = [Self::Lenient, Self::Standard, Self::Ruthless];

    /// What the difficulty is called.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Lenient => "Lenient",
            Self::Standard => "Standard",
            Self::Ruthless => "Ruthless",
        }
    }
}

/// What a game is opened with, as chosen before it.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Opening {
    /// Where it is played.
    pub world: WorldId,
    /// How sharply its bots play.
    pub difficulty: Difficulty,
    /// What kind of game it is.
    pub mode: Mode,
}

impl Opening {
    /// The rules a game opened with this is played by, where `given` are the rules
    /// without. What its world changes is not in them: the game puts that in.
    #[must_use]
    pub fn rules(&self, given: &Rules) -> Rules {
        given.played(self.difficulty, self.mode)
    }
}

/// The bot numbers a difficulty other than Standard puts in place of the
/// rules' own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sharpness {
    /// Ticks between a bot's looks at the market.
    pub look_ticks: NonZeroU16,
    /// How far its idea of a price strays, in percent either way.
    pub whim: u16,
    /// The longest it takes to get going in a land rush, in ticks.
    pub react_ticks: u16,
    /// The most rounds of work it pays for in the price of a plot.
    pub land_rounds: u16,
    /// Units of Rations and Power it buys ahead for the next human.
    pub stock_ahead: u16,
    /// How many credits from the best offer it stops walking and haggles.
    pub haggle: u16,
}

/// The difficulties other than Standard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Difficulties {
    /// The numbers for [`Difficulty::Lenient`].
    pub lenient: Sharpness,
    /// The numbers for [`Difficulty::Ruthless`].
    pub ruthless: Sharpness,
}

impl Rules {
    /// These rules as a game of this `mode` is played at `difficulty`. Standard
    /// and Standard leave them as they are.
    #[must_use]
    pub fn played(&self, difficulty: Difficulty, mode: Mode) -> Self {
        let mut rules = self.clone();
        let sharpness = match difficulty {
            Difficulty::Lenient => Some(self.difficulty.lenient),
            Difficulty::Standard => None,
            Difficulty::Ruthless => Some(self.difficulty.ruthless),
        };
        if let Some(sharpness) = sharpness {
            rules.bots.look_ticks = sharpness.look_ticks;
            rules.bots.whim = sharpness.whim;
            rules.bots.react_ticks = sharpness.react_ticks;
            rules.bots.land_rounds = sharpness.land_rounds;
            rules.bots.stock_ahead = sharpness.stock_ahead;
            rules.bots.haggle = sharpness.haggle;
        }
        self.modes.put_into(&mut rules, mode);
        rules
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standard_leaves_the_rules_and_the_others_put_in_their_numbers() {
        let rules = Rules::standard();
        assert_eq!(rules.played(Difficulty::Standard, Mode::Standard), rules);
        let played = rules.played(Difficulty::Ruthless, Mode::Quick);
        let ruthless = rules.difficulty.ruthless;
        let numbers = (
            played.bots.look_ticks,
            played.bots.whim,
            played.bots.react_ticks,
        );
        assert_eq!(
            numbers,
            (ruthless.look_ticks, ruthless.whim, ruthless.react_ticks)
        );
        let bots = &played.bots;
        let money = (bots.land_rounds, bots.stock_ahead, bots.haggle);
        assert_eq!(
            money,
            (ruthless.land_rounds, ruthless.stock_ahead, ruthless.haggle)
        );
        assert_eq!(played.rounds, rules.modes.quick.rounds);
        let lenient = rules.played(Difficulty::Lenient, Mode::Standard);
        assert_eq!(lenient.bots.whim, rules.difficulty.lenient.whim);
        assert_eq!(lenient.rounds, rules.rounds);
        let looks = |difficulty| rules.played(difficulty, Mode::Standard).bots.look_ticks;
        assert!(looks(Difficulty::Ruthless) < looks(Difficulty::Standard));
        assert!(looks(Difficulty::Standard) < looks(Difficulty::Lenient));
    }
}
