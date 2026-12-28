//! The humans as a fifth trader: what they got away with. Nobody hears of it
//! before the game is over.

use serde::{Deserialize, Serialize};

use super::SEATS;
use super::colony::Worth;
use super::event::Event;
use super::rules::StandingRules;

/// What the humans got away with on one world.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(in crate::sim) struct Loot {
    /// How many got away.
    pub escaped: u16,
    /// What they took, in units of each good.
    pub stock: [i32; 4],
}

impl Loot {
    /// Takes down what the humans did in a tick.
    pub fn hear(&mut self, events: &[Event]) {
        for event in events {
            let (good, units) = match *event {
                Event::Escaped { good, units, .. } => {
                    self.escaped += 1;
                    (good, units)
                }
                Event::Stolen { good, units, .. } => (good, units),
                _ => continue,
            };
            self.stock[good as usize] += units;
        }
    }
}

/// What the humans got away with in a game.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Crowd {
    /// How many got away.
    pub escaped: u16,
    /// How many units of anything they took.
    pub taken: i32,
    /// What it counts for: their goods, as a trader's do, and each who got away. They own
    /// no land, and nobody pays them.
    pub worth: Worth,
}

impl Crowd {
    /// Adds what they got away with on a world where these are the prices at the end.
    pub(in crate::sim) fn bring(&mut self, loot: Loot, prices: [i32; 4], rules: &StandingRules) {
        self.escaped += loot.escaped;
        self.taken += loot.stock.iter().sum::<i32>();
        let goods = loot.stock.iter().zip(prices);
        self.worth.goods += goods.map(|(units, price)| units * price).sum::<i32>();
        self.worth.humans += i32::from(loot.escaped) * i32::from(rules.escapee);
    }

    /// How many traders who came to `totals` the humans stand below: whoever they are level
    /// with too.
    #[must_use]
    pub fn place(&self, totals: [i32; SEATS]) -> usize {
        let own = self.worth.total();
        totals.iter().filter(|total| **total >= own).count()
    }
}
