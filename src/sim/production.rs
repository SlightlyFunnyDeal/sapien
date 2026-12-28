//! Production: what the plots make once everyone has had their upkeep, coming up a
//! unit at a time and then there to be read.

use serde::{Deserialize, Serialize};

use super::colony::{Colony, Good, Plot, Terrain};
use super::dice::Dice;
use super::edge::Edge;
use super::event::Event;
use super::rules::Rules;
use super::standings::Readers;
use super::unrest;
use super::upkeep::upkeep;
use super::{SEATS, Secrets};

/// The numbers production runs on. A kind of land has what it makes of
/// Rations, Power and Alloy, in that order.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProductionRules {
    /// What Fertile plots make.
    pub fertile: [u8; 3],
    /// What Flat plots make.
    pub flat: [u8; 3],
    /// What Hills make.
    pub hills: [u8; 3],
    /// What Mixed plots make.
    pub mixed: [u8; 3],
    /// How many more units every plot makes on this world, by its job.
    pub grows: [u8; 4],
    /// What a plot on any land makes of Rations in a greenhouse, or `None` where they
    /// grow outdoors.
    pub greenhouse: Option<u8>,
    /// How much Power a plot takes, by its job.
    pub power: [u8; 4],
    /// How far a Fertile plot keeps others warm, in plots along rows and columns. A
    /// warm plot takes no Power. `None` where nobody has to be warm.
    pub warmth: Option<u8>,
    /// How many working plots on one job make one more each.
    pub crew: u8,
    /// How many more units a human makes for each upgrade.
    pub upgrade: u8,
    /// How many more units an overworked human makes.
    pub overwork: u8,
    /// What chance adds to a plot's output, one at random.
    pub luck: [i8; 5],
    /// How long each unit takes to show.
    pub dot_ticks: u16,
    /// How long the last one stays when nobody has to read it.
    pub linger_ticks: u16,
}

impl ProductionRules {
    /// What land makes on a job, or `None` for Nepeta, which depends on the
    /// plot, and for the port.
    #[must_use]
    pub fn output(&self, terrain: Option<Terrain>, job: Good) -> Option<u8> {
        let terrain = terrain?;
        if let (Good::Rations, Some(units)) = (job, self.greenhouse) {
            return Some(units);
        }
        let land = match terrain {
            Terrain::Fertile => self.fertile,
            Terrain::Flat => self.flat,
            Terrain::Hills => self.hills,
            Terrain::Mixed => self.mixed,
        };
        land.get(job as usize).copied()
    }

    /// What a plot makes on this job on top of the land: for the world, for an
    /// upgraded human, and for what its owner is good at.
    #[must_use]
    pub fn extra(&self, plot: &Plot, job: Good, edge: &Edge) -> i32 {
        let upgrades = plot.human.map_or(0, |human| human.upgrades);
        let grows = [self.grows, edge.grows].map(|grows| i32::from(grows[job as usize]));
        i32::from(upgrades) * i32::from(self.upgrade) + grows.iter().sum::<i32>()
    }
}

/// The colony, what is hidden in it and its rules.
type Around<'a> = (&'a mut Colony, &'a Secrets, &'a Rules);

/// What the plots make, coming up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Production {
    /// How many units each plot has shown, if it made that many.
    pub shown: u8,
    /// Ticks until the next unit shows, or that the last one stays at least.
    pub left: u16,
    /// Ticks left to read what the plots made, once all of it has shown. They only go by
    /// while several people do.
    pub reading: Option<u16>,
}

impl Production {
    /// Feeds everyone, works out what each plot makes, and keeps it secret
    /// until it shows. In a bad mood the humans have a say in that.
    pub(in crate::sim) fn new(
        (colony, secrets): (&mut Colony, &mut Secrets),
        rules: &Rules,
        (dice, mischief): (&mut Dice, &mut Dice),
        events: &mut Vec<Event>,
    ) -> Self {
        let mut works = upkeep((colony, secrets), rules, events);
        for (works, plot) in works.iter_mut().zip(&colony.plots) {
            *works &= !plot.is_buried();
        }
        let doings = (&rules.unrest, mischief);
        unrest::misbehave((colony, &mut works), doings, events);
        let happening = colony.happening.as_ref();
        for plot in happening.iter().flat_map(|it| &it.struck) {
            works[usize::from(plot.0)] = false;
        }
        let adjusted = |made, job| happening.map_or(made, |it| it.adjust(made, job, &rules.events));
        let edge = |seat| colony.edge(seat, rules);
        let numbers = &rules.production;
        secrets.harvest = (0..colony.plots.len())
            .map(|index| {
                let luck = dice.pick(&numbers.luck).unwrap_or_default();
                let plot = &colony.plots[index];
                let (Some(job), true) = (plot.job(), works[index]) else {
                    return 0;
                };
                let is_crew = |(other, works): (&Plot, &bool)| {
                    *works && other.owner == plot.owner && other.job() == Some(job)
                };
                let crew = colony.plots.iter().zip(&works).filter(|it| is_crew(*it));
                let bonus = i32::from(crew.count() >= usize::from(numbers.crew));
                let grows = numbers
                    .output(plot.terrain, job)
                    .unwrap_or(secrets.richness[index]);
                let late = i32::from(plot.is_overworked()) * i32::from(numbers.overwork);
                let extra = plot
                    .owner
                    .map_or(0, |seat| numbers.extra(plot, job, edge(seat)));
                let made = i32::from(grows) + bonus + extra + late + i32::from(luck);
                adjusted(made.max(0), job).max(0) as u8
            })
            .collect();
        for plot in &mut colony.plots {
            plot.produced = 0;
        }
        let mut production = Self {
            shown: 0,
            left: 0,
            reading: None,
        };
        production.wait((colony, secrets, rules), events);
        production
    }

    /// Plays a tick, and returns whether it is still on. Everybody who has pressed Space
    /// has the rest come up at once, and then goes on from it.
    pub(in crate::sim) fn step(
        &mut self,
        around: Around,
        (readers, ready): (Readers, &mut [bool; SEATS]),
        events: &mut Vec<Event>,
    ) -> bool {
        if let Some(reading) = &mut self.reading {
            self.left = self.left.saturating_sub(1);
            let is_unread = readers.read(reading);
            return (is_unread || self.left > 0) && !readers.skip();
        }
        self.show(around, readers.skip(), events);
        if self.reading.is_some() {
            // Nobody has seen all of it yet, whatever they pressed.
            *ready = [false; SEATS];
        }
        true
    }

    /// Counts a tick off until the next unit shows, or shows all the rest at once if
    /// everybody `is_hurried`.
    fn show(&mut self, around: Around, is_hurried: bool, events: &mut Vec<Event>) {
        self.left = self.left.saturating_sub(1);
        if self.left > 0 && !is_hurried {
            return;
        }
        let (colony, secrets, rules) = around;
        self.shown = if is_hurried {
            secrets.most()
        } else {
            self.shown + 1
        };
        for (plot, made) in colony.plots.iter_mut().zip(&secrets.harvest) {
            plot.produced = self.shown.min(*made);
        }
        events.push(Event::Produced(self.shown));
        self.wait((colony, secrets, rules), events);
    }

    /// Gives what shows now its time, never 0, so a tick passes. If that is all of it,
    /// everyone has what their plots made, and time to read it.
    fn wait(&mut self, (colony, secrets, rules): Around, events: &mut Vec<Event>) {
        if self.shown < secrets.most() {
            self.left = rules.production.dot_ticks.max(1);
            return;
        }
        self.left = rules.production.linger_ticks.max(1);
        self.reading = Some(rules.standings.read_ticks);
        for (index, made) in secrets.harvest.iter().enumerate() {
            let plot = colony.plots[index];
            if let (Some(seat), Some(job)) = (plot.owner, plot.job()) {
                colony.holding_mut(seat).stock[job as usize] += i32::from(*made);
            }
        }
        events.push(Event::Harvested);
    }
}
