//! Upkeep: what cats, humans and plots take each round, and who goes without.

use super::colony::{Colony, Good, PlotId, Terrain};
use super::event::Event;
use super::production::ProductionRules;
use super::rules::Rules;
use super::{SeatId, Secrets};

impl Colony {
    /// Whether Fertile land keeps this plot warm.
    #[must_use]
    pub fn is_warm(&self, plot: PlotId, rules: &ProductionRules) -> bool {
        rules.warmth.is_some_and(|most| {
            let is_vent = |id: &PlotId| self.plot(*id).terrain == Some(Terrain::Fertile);
            PlotId::all().filter(is_vent).any(|vent| {
                let across = vent.column().abs_diff(plot.column());
                across + vent.row().abs_diff(plot.row()) <= most
            })
        })
    }

    /// How much Power this plot takes in a round while a human there does this job.
    #[must_use]
    pub fn power_for(&self, plot: PlotId, job: Good, rules: &ProductionRules) -> u8 {
        let units = rules.power[job as usize];
        if units > 0 && self.is_warm(plot, rules) {
            0
        } else {
            units
        }
    }

    /// Units of `good` that upkeep takes from `seat` in a round as things stand: a
    /// Ration for the cat and for each human, and what each plot takes in Power.
    #[must_use]
    pub fn need(&self, seat: SeatId, good: Good, rules: &ProductionRules) -> i32 {
        let is_theirs = |id: &PlotId| self.plot(*id).owner == Some(seat);
        let theirs = PlotId::all().filter(is_theirs);
        let power = |id| Some(self.power_for(id, self.plot(id).job()?, rules));
        match good {
            Good::Rations => 1 + self.jobs(seat).count() as i32,
            Good::Power => theirs.filter_map(power).map(i32::from).sum(),
            Good::Alloy | Good::Nepeta => 0,
        }
    }
}

/// Takes everyone's Rations and Power, the cat first and then their humans in
/// the order of their plots, and takes down what the humans mind. Returns which
/// plots work.
pub(in crate::sim) fn upkeep(
    (colony, secrets): (&mut Colony, &mut Secrets),
    rules: &Rules,
    events: &mut Vec<Event>,
) -> Vec<bool> {
    let mut works = vec![false; colony.plots.len()];
    for seat in SeatId::ALL {
        let mut stock = colony.holding(seat).stock;
        let mut missing = [0; 2];
        let mut take = |good: Good, units: u8| {
            let left = &mut stock[good as usize];
            let is_enough = *left >= i32::from(units);
            if is_enough {
                *left -= i32::from(units);
            } else {
                missing[good as usize] += 1;
            }
            is_enough
        };
        let is_fed = take(Good::Rations, 1);
        for (id, works) in PlotId::all().zip(&mut works) {
            let plot = colony.plot(id);
            if let (true, Some(job)) = (plot.owner == Some(seat), plot.job()) {
                let power = colony.power_for(id, job, &rules.production);
                *works = take(Good::Rations, 1) && take(Good::Power, power);
            }
        }
        // A cat that went without is no concern of theirs.
        let unfed = missing[Good::Rations as usize] - i32::from(!is_fed);
        let unpowered = missing[Good::Power as usize];
        let minds = &rules.unrest;
        secrets.stir(unfed * i32::from(minds.unfed) + unpowered * i32::from(minds.unpowered));
        let holding = colony.holding_mut(seat);
        (holding.stock, holding.is_unfed) = (stock, !is_fed);
        for (good, units) in Good::ALL.into_iter().zip(missing) {
            if units > 0 {
                events.push(Event::Short { seat, good, units });
            }
        }
    }
    let humans = colony.plots.iter().filter(|plot| plot.human.is_some());
    secrets.stir(humans.count() as i32 * i32::from(rules.unrest.human));
    works
}
