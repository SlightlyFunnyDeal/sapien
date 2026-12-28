//! What kind of game it is, as chosen before it, and the numbers that are others for it.

use serde::{Deserialize, Serialize};

use super::Good;
use super::market::percent;
use super::rules::Rules;

/// What kind of game it is.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    /// The rules' own numbers.
    #[default]
    Standard,
    /// Few rounds, and no Nepeta.
    Quick,
    /// A few worlds one after another.
    Campaign,
}

impl Mode {
    /// Every mode, the usual one first.
    pub const ALL: [Self; 3] = [Self::Standard, Self::Quick, Self::Campaign];

    /// What it is called.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Standard => "Standard",
            Self::Quick => "Quick",
            Self::Campaign => "Campaign",
        }
    }

    /// The modes a game with strangers may be in for whoever comes with this one. A
    /// campaign takes three times as long, so nobody gets into one unasked.
    #[must_use]
    pub const fn among_strangers(self) -> &'static [Self] {
        match self {
            Self::Standard | Self::Quick => &[Self::Standard, Self::Quick],
            Self::Campaign => &[Self::Campaign],
        }
    }
}

/// What the modes other than Standard put in place of the rules' own numbers.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Modes {
    /// The numbers for [`Mode::Quick`].
    pub quick: Quick,
    /// The numbers for [`Mode::Campaign`].
    pub campaign: Campaign,
}

/// What a quick game has in place of the rules' own numbers.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Quick {
    /// How many rounds it has.
    pub rounds: u32,
    /// Whether Nepeta is grown.
    pub has_nepeta: bool,
    /// How much of what a race has more or less at the start counts, in percent.
    pub purse: u8,
    /// What whoever gets interest gets each round, in percent.
    pub interest: u16,
    /// The base price of Alloy, and how much of it is wanted on top of what the traders
    /// need.
    pub alloy: (u16, u16),
    /// The least Unrest it starts with, in hundredths of a point.
    pub unrest: i32,
    /// What each human at work adds to it every round, in hundredths of a point.
    pub human: u16,
    /// What a human who got away counts for, for the humans, in percent of the usual.
    pub escapee: u8,
    /// What the colony has to come to for each better grade.
    pub grades: [i32; 3],
}

/// What a campaign has in place of the rules' own numbers.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Campaign {
    /// How many worlds it goes to.
    pub worlds: u8,
    /// What a human who got away counts for, for the humans, in percent of the usual.
    pub escapee: u8,
}

impl Modes {
    /// Puts the numbers of `mode` into `rules`.
    pub(in crate::sim) fn put_into(&self, rules: &mut Rules, mode: Mode) {
        match mode {
            Mode::Standard => {}
            Mode::Quick => self.quick.put_into(rules),
            Mode::Campaign => {
                rules.worlds = self.campaign.worlds;
                rules.standings.revalue(self.campaign.escapee);
            }
        }
    }
}

impl Quick {
    fn put_into(&self, rules: &mut Rules) {
        (rules.rounds, rules.has_nepeta) = (self.rounds, self.has_nepeta);
        for race in &mut rules.races {
            // No more than it was, so it still fits.
            race.purse = percent(race.purse.into(), self.purse.min(100).into()) as i16;
            if let Some(interest) = &mut race.interest {
                interest.percent = self.interest;
            }
        }
        let alloy = &mut rules.market.goods[Good::Alloy as usize];
        (alloy.base, alloy.spare_demand) = self.alloy;
        (rules.unrest.start, rules.unrest.human) = (self.unrest, self.human);
        rules.standings.revalue(self.escapee);
        rules.standings.grades = self.grades;
    }
}
