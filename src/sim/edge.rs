//! What each race is good at: its edge, and the places in the colony it shows.

use serde::Deserialize;

use super::colony::Colony;
use super::dice::Dice;
use super::event::Event;
use super::market::percent;
use super::rules::Rules;
use super::{Race, SeatId};

/// What sets a race apart. A field left out of the rules does nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Edge {
    /// Credits they start with beyond the usual, or short of it when below 0.
    pub purse: i16,
    /// How fast they walk on a turn, in percent of the usual.
    pub walk: u16,
    /// Units each of their plots makes on top, by good.
    pub grows: [u8; 4],
    /// How much less the store charges them and how much more it pays, in percent.
    pub store: u16,
    /// What their credits bring in by themselves, if they do.
    pub interest: Option<Interest>,
    /// Whether nothing bad ever happens to them as their turn begins.
    pub is_spared: bool,
    /// What outfits cost them, if not the usual.
    pub outfits: Option<Outfits>,
    /// The mind that everyone of the race shares, if they do.
    pub mind: Option<Mind>,
}

/// One mind for a whole race. One trader at most has it in a round, for a longer turn
/// and a look at how much Unrest there is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mind {
    /// It is somebody's in one round of this many.
    pub one_in: u8,
    /// How long their turn is, in percent of the usual.
    pub turn: u16,
}

/// What credits in hand bring in each round.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Interest {
    /// In percent.
    pub percent: u16,
    /// The most in a round, in credits.
    pub most: u16,
}

/// What equipping a human costs, in credits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Outfits {
    /// For one without a job.
    pub first: u16,
    /// For one who had another job.
    pub next: u16,
}

impl Default for Edge {
    fn default() -> Self {
        Self {
            purse: 0,
            walk: 100,
            grows: [0; 4],
            store: 0,
            interest: None,
            is_spared: false,
            outfits: None,
            mind: None,
        }
    }
}

impl Rules {
    /// What a race is good at.
    #[must_use]
    pub const fn edge(&self, race: Race) -> &Edge {
        &self.races[race as usize]
    }
}

impl Colony {
    /// What the trader in `seat` is good at.
    ///
    /// # Panics
    ///
    /// Panics for a seat the game does not have.
    #[must_use]
    pub const fn edge<'a>(&self, seat: SeatId, rules: &'a Rules) -> &'a Edge {
        rules.edge(self.cats[seat.0 as usize].race)
    }

    /// How far the cat of `seat` walks in a tick of its turn, in 1/256 of a pixel.
    pub(in crate::sim) fn walk_speed(&self, seat: SeatId, rules: &Rules) -> u16 {
        let speed = percent(rules.walk_speed.into(), self.edge(seat, rules).walk);
        speed.min(u16::MAX.into()) as u16
    }

    /// What an outfit costs `seat`, in credits, for a human who `had_job` before
    /// or one who comes with nothing.
    ///
    /// # Panics
    ///
    /// Panics for a seat the game does not have.
    #[must_use]
    pub fn outfit_price(&self, seat: SeatId, had_job: bool, rules: &Rules) -> i32 {
        let price = match self.edge(seat, rules).outfits {
            Some(outfits) if had_job => outfits.next,
            Some(outfits) => outfits.first,
            None => rules.turn.outfit_price,
        };
        price.into()
    }

    /// Who has the shared mind this round, if anyone.
    pub(in crate::sim) fn lend_mind(&self, rules: &Rules, dice: &mut Dice) -> Option<SeatId> {
        let mind = |seat: SeatId| self.edge(seat, rules).mind;
        let sharers: Vec<_> = SeatId::ALL
            .into_iter()
            .filter_map(|seat| Some((seat, mind(seat)?.one_in)))
            .collect();
        let (seat, one_in) = dice.pick(&sharers)?;
        (dice.roll(one_in.into()) == 0).then_some(seat)
    }

    /// Pays everyone what their credits bring in, if they do.
    pub(in crate::sim) fn pay_interest(&mut self, rules: &Rules, events: &mut Vec<Event>) {
        for seat in SeatId::ALL {
            let Some(interest) = self.edge(seat, rules).interest else {
                continue;
            };
            let in_hand = &mut self.holding_mut(seat).credits;
            let credits = percent(*in_hand, interest.percent).min(interest.most.into());
            if credits > 0 {
                *in_hand += credits;
                events.push(Event::Interest { seat, credits });
            }
        }
    }
}
