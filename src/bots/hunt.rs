//! A bot's hunt: it runs down the nearest human and pounces. It looks at where
//! they are only so often, and goes by what it last saw.

use crate::sim::{Hunt, Input, Position, Uprising, UprisingRules};

use super::walk::towards;

/// What a bot last saw of who it is after, and the tick it looks again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::bots) struct Chase {
    after: Option<Position>,
    look_at: u64,
}

impl Chase {
    /// A look at who is nearest now, to go by for `ticks`.
    pub fn look(uprising: &Uprising, hunt: &Hunt, (tick, ticks): (u64, u16)) -> Self {
        let places = uprising.quarry(hunt.seat).map(|human| human.at);
        Self {
            after: places.min_by_key(|place| place.away(hunt.at)),
            look_at: tick + u64::from(ticks),
        }
    }

    /// Whether it is time to look again.
    pub const fn is_old(&self, tick: u64) -> bool {
        tick >= self.look_at
    }

    /// What it does with this tick.
    pub fn input(&self, hunt: &Hunt, rules: &UprisingRules) -> Input {
        let Some(place) = self.after else {
            return Input::Walk(None);
        };
        if place.is_within(hunt.at, rules.reach) {
            return Input::Act;
        }
        Input::Walk(towards(hunt.at, place, rules.hunt_speed))
    }
}
