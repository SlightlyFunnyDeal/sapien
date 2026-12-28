//! What The Vet does for a human: how often, what it takes, and what comes of it.

use super::SeatId;
use super::colony::{Colony, Worker};
use super::rules::{Rules, StandingRules, TurnRules};
use super::turn::Hands;

/// How often a human can go there.
pub const VISITS: usize = 3;

impl TurnRules {
    /// What the next visit takes for a human with this many upgrades, in units of
    /// Alloy. `None` after the last.
    #[must_use]
    pub fn next_visit(&self, upgrades: u8) -> Option<i32> {
        let alloy = self.upgrade_alloy.get(usize::from(upgrades));
        alloy.map(|alloy| (*alloy).into())
    }
}

impl Hands {
    /// How often the human in them has been upgraded.
    #[must_use]
    pub const fn upgrades(self) -> u8 {
        match self {
            Self::Human { upgrades, .. } => upgrades,
            Self::Empty | Self::Survey => 0,
        }
    }
}

impl StandingRules {
    /// What a human at work with this many upgrades counts for, in credits.
    #[must_use]
    pub fn worker(&self, upgrades: u8) -> i32 {
        let had = self.upgrades.iter().take(upgrades.into());
        i32::from(self.human) + had.copied().map(i32::from).sum::<i32>()
    }
}

impl Colony {
    /// Units of Alloy `seat` could spend at The Vet next round: enough for the
    /// cheapest visit of one of its humans, while there are turns left.
    #[must_use]
    pub fn vet_alloy(&self, seat: SeatId, rules: &Rules) -> i32 {
        let next = |human: Worker| rules.turn.next_visit(human.upgrades);
        let cheapest = self.humans(seat).filter_map(next).min();
        cheapest.filter(|_| self.round < rules.rounds).unwrap_or(0)
    }
}
