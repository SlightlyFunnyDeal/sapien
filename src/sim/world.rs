//! Worlds, read from `assets/worlds`, the map a game lays out on one, and the
//! rules it changes.

use std::iter::{repeat, repeat_n};

use ron::error::SpannedError;
use serde::{Deserialize, Serialize};

use super::colony::{PLOTS, Plot, PlotId, Terrain};
use super::dice::Dice;
use super::happening::ColonyEvent;
use super::rules::Rules;

/// Which world a game is played on.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum WorldId {
    /// Two rivers, and nothing else to learn.
    #[default]
    Temperate,
    /// Power is easy there, and food is not.
    Desert,
    /// Humans are cheap there, and already uneasy.
    PenalColony,
    /// Everything grows there, and whispers don't carry.
    Jungle,
    /// Alloy is easy there, and now and then lava makes Hills of other land.
    Volcanic,
    /// Everything takes twice the Power there but what a vent keeps warm.
    IceMoon,
    /// Nothing grows there but in greenhouses, whose lamps take Power.
    AsteroidBelt,
}

impl WorldId {
    /// Every world, the one to learn on first.
    pub const ALL: [Self; 7] = [
        Self::Temperate,
        Self::Desert,
        Self::PenalColony,
        Self::Jungle,
        Self::Volcanic,
        Self::IceMoon,
        Self::AsteroidBelt,
    ];

    /// What it is called.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Temperate => "Temperate",
            Self::Desert => "Desert",
            Self::PenalColony => "Penal colony",
            Self::Jungle => "Jungle",
            Self::Volcanic => "Volcanic",
            Self::IceMoon => "Ice moon",
            Self::AsteroidBelt => "Asteroid belt",
        }
    }
}

/// The rules' numbers that are others on a world. What a world leaves out is as
/// the rules have it.
#[derive(Debug, Default, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct WorldRules {
    /// How many more units every plot makes, by its job.
    pub grows: Option<[u8; 4]>,
    /// How much Power a plot takes, by its job.
    pub power: Option<[u8; 4]>,
    /// How far Fertile land keeps plots warm.
    pub warmth: Option<u8>,
    /// What any plot makes of Rations in a greenhouse.
    pub greenhouse: Option<u8>,
    /// What a human costs.
    pub human_price: Option<u16>,
    /// The least Unrest a game starts with, in hundredths of a point.
    pub unrest: Option<i32>,
    /// What a human who got away counts for, for the humans, in percent of the usual.
    pub escapee: Option<u8>,
    /// How many plots from the cat whose turn it is a plotter is heard.
    pub earshot: Option<u8>,
}

/// Where a game is played: its port, how much there is of each kind of land, what
/// happens there and what is different.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct World {
    /// Which one it is.
    pub id: WorldId,
    /// The port's column and row.
    pub port: (u8, u8),
    /// The first and last column each river may run down.
    pub rivers: Vec<(u8, u8)>,
    /// How many plots are Fertile beside those on a river.
    pub oases: u8,
    /// How many plots are Hills.
    pub hills: u8,
    /// How many plots are Mixed.
    pub mixed: u8,
    /// What a plot's Nepeta richness is drawn from.
    pub richness: Vec<u8>,
    /// How many cards of each event are in the colony's deck. One is drawn each
    /// round.
    pub events: Vec<(ColonyEvent, u8)>,
    /// What it changes in the rules.
    pub changes: WorldRules,
}

impl World {
    /// Reads a world from RON text.
    ///
    /// # Errors
    ///
    /// Returns the parser's error, with its position, when the text is not
    /// RON, lacks a value, or names one a world doesn't have.
    pub fn from_ron(text: &str) -> Result<Self, SpannedError> {
        ron::from_str(text)
    }

    /// A world the game ships with, from its file in `assets/worlds`.
    ///
    /// # Panics
    ///
    /// Panics if that file does not parse, which a test rules out.
    #[must_use]
    pub fn of(id: WorldId) -> Self {
        let text = match id {
            WorldId::Temperate => include_str!("../../assets/worlds/temperate.ron"),
            WorldId::Desert => include_str!("../../assets/worlds/desert.ron"),
            WorldId::PenalColony => include_str!("../../assets/worlds/penal_colony.ron"),
            WorldId::Jungle => include_str!("../../assets/worlds/jungle.ron"),
            WorldId::Volcanic => include_str!("../../assets/worlds/volcanic.ron"),
            WorldId::IceMoon => include_str!("../../assets/worlds/ice_moon.ron"),
            WorldId::AsteroidBelt => include_str!("../../assets/worlds/asteroid_belt.ron"),
        };
        Self::from_ron(text).expect("every file in assets/worlds parses, as its test checks")
    }

    /// The plot the port stands on.
    ///
    /// # Panics
    ///
    /// Panics if that is not on the map.
    #[must_use]
    pub const fn port(&self) -> PlotId {
        PlotId::at(self.port.0, self.port.1)
    }

    /// A map of this world. Its plots don't tell how rich they are.
    pub(in crate::sim) fn lay_out(&self, dice: &mut Dice) -> Vec<Plot> {
        let rivers: Vec<u8> = self
            .rivers
            .iter()
            .map(|(first, last)| {
                let width = usize::from(last.saturating_sub(*first)) + 1;
                first + dice.roll(width) as u8
            })
            .collect();
        let is_dry = |plot: &PlotId| *plot != self.port() && !rivers.contains(&plot.column());
        let mut dry: Vec<PlotId> = PlotId::all().filter(is_dry).collect();
        dice.shuffle(&mut dry);

        let mut terrain = [Some(Terrain::Fertile); PLOTS];
        terrain[usize::from(self.port().0)] = None;
        let scattered = [
            (Terrain::Hills, self.hills),
            (Terrain::Mixed, self.mixed),
            (Terrain::Fertile, self.oases),
        ]
        .into_iter()
        .flat_map(|(kind, plots)| repeat_n(kind, plots.into()))
        .chain(repeat(Terrain::Flat));
        for (plot, kind) in dry.into_iter().zip(scattered) {
            terrain[usize::from(plot.0)] = Some(kind);
        }
        let plot = |terrain| Plot {
            terrain,
            owner: None,
            human: None,
            produced: 0,
            richness: None,
        };
        terrain.map(plot).into()
    }

    /// How rich each plot is in Nepeta.
    pub(in crate::sim) fn enrich(&self, dice: &mut Dice) -> Vec<u8> {
        let draw = |_| dice.pick(&self.richness).unwrap_or_default();
        PlotId::all().map(draw).collect()
    }
}

impl Rules {
    /// These rules as they are on `world`, where they are without any world's changes.
    #[must_use]
    pub fn on(&self, world: &World) -> Self {
        let mut rules = self.clone();
        let changes = &world.changes;
        let production = &mut rules.production;
        production.grows = changes.grows.unwrap_or(production.grows);
        production.power = changes.power.unwrap_or(production.power);
        production.warmth = changes.warmth.or(production.warmth);
        production.greenhouse = changes.greenhouse.or(production.greenhouse);
        rules.turn.human_price = changes.human_price.unwrap_or(rules.turn.human_price);
        rules.unrest.start = rules.unrest.start.max(changes.unrest.unwrap_or(0));
        rules.standings.revalue(changes.escapee.unwrap_or(100));
        rules.unrest.earshot = changes.earshot.or(rules.unrest.earshot);
        rules
    }
}
