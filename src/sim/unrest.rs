//! Unrest: how much the humans mind, in hundredths of a point. The number is a
//! secret. What shows is the mood it made as the turns began, and which plots
//! have a human who plots.

use serde::{Deserialize, Serialize};

use super::colony::{Colony, Good, PlotId, Plotting};
use super::dice::Dice;
use super::event::Event;
use super::rules::UnrestRules;
use super::{SeatId, Secrets};

/// How the humans take it, as anyone can see.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Mood {
    /// They work and idle.
    #[default]
    Calm,
    /// Some plot, and Alloy goes missing.
    Uneasy,
    /// More of them plot, and some of that comes to something.
    Angry,
    /// Nobody looks at you.
    Furious,
}

impl UnrestRules {
    /// The mood this much Unrest makes.
    fn mood(&self, unrest: i32) -> Mood {
        let [uneasy, angry, furious] = self.moods;
        match unrest {
            _ if unrest >= furious => Mood::Furious,
            _ if unrest >= angry => Mood::Angry,
            _ if unrest >= uneasy => Mood::Uneasy,
            _ => Mood::Calm,
        }
    }
}

impl Secrets {
    /// Takes down what the humans mind, or what calms them.
    pub fn stir(&mut self, by: i32) {
        self.unrest = (self.unrest + by).max(0);
    }
}

/// Settles the mood for a round. In a calm one nobody plots but the incited,
/// and in any other more start to, the likelier the more Unrest there is. Nobody who
/// had soup does.
pub(in crate::sim) fn settle(
    colony: &mut Colony,
    unrest: i32,
    (rules, dice): (&UnrestRules, &mut Dice),
    events: &mut Vec<Event>,
) {
    let (from, to) = (colony.mood, rules.mood(unrest));
    let chance = unrest * i32::from(rules.plotting) / 100;
    for human in colony.humans_mut() {
        let starts = dice.happens(chance) && !human.had_soup;
        human.plotting = match human.plotting {
            Plotting::Incited => Plotting::Incited,
            Plotting::Yes if to > Mood::Calm => Plotting::Yes,
            Plotting::No if to > Mood::Calm && starts => Plotting::Yes,
            _ => Plotting::No,
        };
    }
    colony.mood = to;
    if from != to {
        events.push(Event::MoodChanged { from, to });
    }
}

/// What the humans take and break in the colony's mood, once everyone has
/// eaten: one Alloy here and there from whoever has more, and the work of one plotter.
/// `works` says which plots would make something.
pub(in crate::sim) fn misbehave(
    (colony, works): (&mut Colony, &mut [bool]),
    (rules, dice): (&UnrestRules, &mut Dice),
    events: &mut Vec<Event>,
) {
    let mut is_due = |chance: u16| dice.happens(chance.into());
    if colony.mood >= Mood::Uneasy {
        for seat in SeatId::ALL {
            let good = Good::Alloy;
            let stock = &mut colony.holding_mut(seat).stock[good as usize];
            if is_due(rules.theft) && *stock > 1 {
                *stock -= 1;
                let units = 1;
                events.push(Event::Stolen { seat, good, units });
            }
        }
    }
    if colony.mood >= Mood::Angry && is_due(rules.sabotage) {
        let plotters: Vec<(PlotId, SeatId)> = PlotId::all()
            .filter(|plot| works[usize::from(plot.0)])
            .map(|plot| (plot, colony.plot(plot)))
            .filter(|(_, plot)| plot.is_plotting())
            .filter_map(|(id, plot)| Some((id, plot.owner?)))
            .collect();
        if let Some((plot, seat)) = dice.pick(&plotters) {
            works[usize::from(plot.0)] = false;
            events.push(Event::Sabotaged { seat, plot });
        }
    }
}
