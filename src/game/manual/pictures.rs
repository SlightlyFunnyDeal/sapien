//! The picture beside each page's text, put together from the game's own
//! sprites. Places are in pixels of a halved sprite, and a large window draws
//! everything at twice that. Those on how it began, the modes and the worlds are with
//! their words.

mod game;
mod round;
mod trade;

use super::pages::Topic;
use super::races;
use crate::game::sketch::Sketch;
use crate::sim::{Good, Plot, Race, Rules, Terrain, Worker};

/// A free plot of this kind.
pub(super) const fn free(terrain: Terrain) -> Plot {
    Plot {
        terrain: Some(terrain),
        owner: None,
        human: None,
        produced: 0,
        richness: None,
    }
}

/// The plot the base is on.
pub(super) const BASE: Plot = Plot {
    terrain: None,
    ..free(Terrain::Flat)
};

/// A plot with a human on this job who made so many units.
pub(super) const fn worked(terrain: Terrain, job: Good, produced: u8) -> Plot {
    Plot {
        human: Some(Worker::new(job)),
        produced,
        ..free(terrain)
    }
}

impl Sketch<'_> {
    /// Draws a topic's picture, with numbers from the rules as the world has them and
    /// from those `given`, without any mode's.
    pub fn draw(&mut self, topic: Topic, (rules, given): (&Rules, &Rules)) {
        match topic {
            Topic::Keys => self.keys(),
            Topic::Winning => self.winning(),
            Topic::Modes => self.modes(given),
            Topic::Races => self.races(&Race::ALL[..races::FIRST]),
            Topic::MoreRaces => self.races(&Race::ALL[races::FIRST..]),
            Topic::Worlds => self.worlds(),
            Topic::DesertPenal => self.desert_and_penal(),
            Topic::JungleLava => self.jungle_and_lava(),
            Topic::IceAsteroid => self.ice_and_asteroid(),
            Topic::Online => self.online(),
            Topic::WithOthers => self.with_others(),
            Topic::Round => self.round(),
            Topic::Land => self.land(rules),
            Topic::LandRush => self.land_rush(),
            Topic::LandSale => self.land_sale(rules),
            Topic::YourTurn => self.your_turn(),
            Topic::Base => self.base(),
            Topic::Humans => self.humans(),
            Topic::Vet => self.vet(),
            Topic::Unrest => self.unrest(),
            Topic::Soup => self.soup(),
            Topic::Restructuring => self.restructuring(),
            Topic::Events => self.events(),
            Topic::Production => self.production(),
            Topic::Goods => self.goods(),
            Topic::Auction => self.auction(),
            Topic::Store => self.store(),
            Topic::Prices => self.prices(rules),
        }
    }
}
