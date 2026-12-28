//! From world to world: a campaign plays a whole game on each of a few, and adds up what
//! everybody comes to.

use serde::{Deserialize, Serialize};

use super::dice::Chance;
use super::incident::Incidents;
use super::opening::Cat;
use super::rules::Rules;
use super::world::{World, WorldId};
use super::{Colony, Event, Flight, Game, Phase, SEATS, SeatId, Secrets, View};

/// A world that is done.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Done {
    /// Which one.
    pub world: WorldId,
    /// What each trader came to there.
    pub standings: [i32; SEATS],
}

/// How far a game is on its way from world to world.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Journey {
    /// The worlds that are done, in their order.
    pub done: Vec<Done>,
    /// The world that comes next, from when the present one is done until the ship lands.
    pub next: Option<WorldId>,
}

impl Journey {
    /// Which world the game is on, counted from 1, until it is over.
    #[must_use]
    pub const fn nth(&self) -> usize {
        self.done.len() + self.next.is_none() as usize
    }

    /// What each trader has come to on the worlds that are done.
    #[must_use]
    pub fn totals(&self) -> [i32; SEATS] {
        let mut totals = [0; SEATS];
        for done in &self.done {
            for (total, standing) in totals.iter_mut().zip(done.standings) {
                *total += standing;
            }
        }
        totals
    }
}

impl View {
    /// Everyone, whoever has come to the most on the worlds that are done first. Of two
    /// that are level, the one in the game's lower seat comes first.
    #[must_use]
    pub fn leaders(&self) -> [SeatId; SEATS] {
        self.colony.ranked(self.journey.totals())
    }
}

/// A colony on `world` before its first round, and its secrets.
///
/// # Panics
///
/// Panics if the world's port is not on the map.
pub(in crate::sim) fn found(
    world: &World,
    cats: [Cat; SEATS],
    rules: &Rules,
    chance: &mut Chance,
) -> (Colony, Secrets) {
    let plots = world.lay_out(&mut chance.map);
    let secrets = Secrets::new(
        world.enrich(&mut chance.richness),
        world.deck(&mut chance.events),
        Incidents::new(&rules.incidents, &mut chance.incidents),
        rules.unrest.start,
    );
    (Colony::new((world, plots), cats, rules), secrets)
}

/// The ship coming in, and the traders walking out of it.
pub(in crate::sim) fn arrival(rules: &Rules) -> Phase {
    let opening = &rules.opening;
    Phase::Arrival(Flight {
        left: opening.flight_ticks.saturating_add(opening.walk_ticks),
    })
}

impl Game {
    /// Writes down what everybody came to on this world, whose last round is over. Another
    /// one comes by chance, unless it was the last.
    pub(in crate::sim) fn end_world(&mut self, events: &mut Vec<Event>) -> Phase {
        let colony = &self.colony;
        self.crowd
            .bring(self.secrets.loot, colony.prices, &self.rules.standings);
        self.journey.done.push(Done {
            world: colony.world,
            standings: colony.holdings.map(|holding| holding.standing),
        });
        let done = &self.journey.done;
        if done.len() < usize::from(self.rules.worlds) {
            let is_new = |world: &WorldId| done.iter().all(|it| it.world != *world);
            let new: Vec<_> = WorldId::ALL.into_iter().filter(is_new).collect();
            self.journey.next = self.chance.worlds.pick(&new);
        }
        if self.journey.next.is_some() {
            return self.standings();
        }
        events.push(Event::GameOver);
        Phase::Over
    }

    /// Goes on to `world` with the same traders, who have there what everybody has at the
    /// start.
    pub(in crate::sim) fn move_to(&mut self, world: WorldId) -> Phase {
        let world = World::of(world);
        self.rules = self.given.on(&world);
        let cats = self.colony.cats;
        (self.colony, self.secrets) = found(&world, cats, &self.rules, &mut self.chance);
        arrival(&self.rules)
    }
}
