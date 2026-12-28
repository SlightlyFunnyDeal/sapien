//! The salvage beacon: some rounds it lights up on a plot during somebody's turn,
//! and pays the first cat that walks there.

use serde::Deserialize;

use super::SeatId;
use super::colony::{Colony, PlotId};
use super::dice::Dice;
use super::event::Event;
use super::turn::Around;

/// The numbers the beacon runs on.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BeaconRules {
    /// It is due in one round of this many.
    pub one_in: u8,
    /// How far into a turn it lights up at the latest, in ticks of its clock.
    pub within_ticks: u16,
    /// What it pays, in credits.
    pub credits: u16,
}

/// A beacon still to light up this round.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::sim) struct Salvage {
    pub plot: PlotId,
    /// Whose turn it lights up in.
    pub seat: SeatId,
    /// How many ticks of their clock are left until it does.
    pub after: u16,
}

impl Salvage {
    /// This round's, if it is to have one.
    pub fn roll(colony: &Colony, rules: &BeaconRules, dice: &mut Dice) -> Option<Self> {
        let plots: Vec<_> = PlotId::all().filter(|plot| *plot != colony.port).collect();
        // All are rolled every time, so a round without one leaves the later ones
        // as they were.
        let is_due = dice.roll(rules.one_in.into()) == 0;
        let salvage = Self {
            plot: dice.pick(&plots)?,
            seat: dice.pick(&SeatId::ALL)?,
            after: dice.roll(rules.within_ticks.into()) as u16,
        };
        is_due.then_some(salvage)
    }
}

/// Plays a tick of `seat`'s turn, with their cat on `plot` or in the base: pays
/// them if the beacon is there, and lights one that is due.
pub(in crate::sim) fn step(
    (seat, plot): (SeatId, Option<PlotId>),
    around: &mut Around,
    events: &mut Vec<Event>,
) {
    let (colony, due) = (&mut *around.colony, &mut around.secrets.salvage);
    if plot.is_some() && colony.beacon == plot {
        let credits = around.rules.beacon.credits.into();
        colony.holding_mut(seat).credits += credits;
        colony.beacon = None;
        events.push(Event::Salvaged { seat, credits });
    }
    let Some(salvage) = due.as_mut().filter(|salvage| salvage.seat == seat) else {
        return;
    };
    if salvage.after > 0 {
        salvage.after -= 1;
        return;
    }
    colony.beacon = Some(salvage.plot);
    *due = None;
    events.push(Event::BeaconLit);
}
