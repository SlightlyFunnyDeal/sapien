//! What each world is like: four of the manual's topics, and a line where one is
//! chosen.

use std::sync::LazyLock;

use super::pages::filled;
use super::pictures::{BASE, free, worked};
use crate::game::colony;
use crate::game::sketch::Sketch;
use crate::sim::{ColonyEvent, Good, Plot, Rules, Terrain, World, WorldId};

/// Each world's line, in the rules' order.
const WORLDS: [&str; WorldId::ALL.len()] = [
    "Temperate. A base in the middle, two rivers, and no rules of its own.",
    "Desert. Power plots make {power} more. Little land is Fertile. Sandstorms bury plots.",
    "Penal colony. Humans cost {cheap}, and are uneasy from the start.",
    "Jungle. Rations plots make {crops} more, and Nepeta grows well. Schemers are hard to spot.",
    "Volcanic. Alloy plots make {ore} more. Now and then lava turns plots into Hills.",
    "Ice moon. Plots take {cold} Power, and none by a vent. There are few vents.",
    "Asteroid belt. Rations grow in greenhouses, which take {lamps} Power. Power plots make {sun} more.",
];

/// What the manual says of them, on four topics.
pub(super) const PAGES: [&[&str]; 4] = [
    &[
        "There are seven. Choose one in the settings. Each has its own land, rules and disaster.",
        WORLDS[0],
        "A good one to start on. Now and then a flood comes, and plots on a river make nothing that round.",
        "The prices in this book are those of the world you are on. It changes them by itself.",
    ],
    &[
        WORLDS[1],
        "A buried plot makes nothing. Pick up its human, buy it a new outfit, and put it back.",
        WORLDS[2],
        "Now and then a gate is left open, and they run.",
        "Both have their base at an edge, with one way out.",
    ],
    &[
        WORLDS[3],
        "On other worlds a bubble shows who is scheming. Here you only see it with your cat on that plot or next to it. Creepers may stop all Power plots for a round.",
        WORLDS[4],
        "It takes {lava} side by side, which make nothing that round. From then on they suit Alloy best.",
    ],
    &[
        WORLDS[5],
        "A vent warms its plot and the four next to it. Now and then a deep freeze stops all others for a round.",
        WORLDS[6],
        "Greenhouses make {house} Rations on any land. Now and then a rock stops a plot and all round it. Rich Nepeta is left there.",
    ],
];

/// What a world is like, with its numbers.
pub(in crate::game) fn world(id: WorldId, rules: &Rules) -> String {
    filled(WORLDS[id as usize], &numbers(rules))
}

/// Each number the lines name, by its key.
pub(super) fn numbers(rules: &Rules) -> [(&'static str, u32); 9] {
    static WORLDS: LazyLock<[World; WorldId::ALL.len()]> =
        LazyLock::new(|| WorldId::ALL.map(World::of));
    let on = |id: WorldId| rules.on(&WORLDS[id as usize]);
    let more = |id, job| u32::from(on(id).production.grows[job as usize]);
    let cheap = on(WorldId::PenalColony).turn.human_price;
    let cold = on(WorldId::IceMoon).production.power[Good::Alloy as usize];
    let belt = on(WorldId::AsteroidBelt).production;
    [
        ("{power}", more(WorldId::Desert, Good::Power)),
        ("{cheap}", cheap.into()),
        ("{crops}", more(WorldId::Jungle, Good::Rations)),
        ("{ore}", more(WorldId::Volcanic, Good::Alloy)),
        ("{lava}", rules.events.lava.into()),
        ("{cold}", cold.into()),
        ("{lamps}", belt.power[Good::Rations as usize].into()),
        ("{sun}", belt.grows[Good::Power as usize].into()),
        ("{house}", belt.greenhouse.unwrap_or_default().into()),
    ]
}

/// How far down the picture each of its two strips is, with the name over it.
const FIRST: usize = 1;
const SECOND: usize = 25;

impl Sketch<'_> {
    /// Temperate, and what a flood leaves of it.
    pub fn worlds(&mut self) {
        let plots = [free(Terrain::Fertile), BASE, free(Terrain::Hills)];
        let flood = Some((ColonyEvent::Flood, 0));
        self.strip(FIRST, WorldId::Temperate, plots, None);
        self.strip(SECOND, WorldId::Temperate, plots, flood);
    }

    /// A plot under a dune, and an open gate.
    pub fn desert_and_penal(&mut self) {
        let mut buried = worked(Terrain::Flat, Good::Power, 0);
        if let Some(human) = &mut buried.human {
            human.is_buried = true;
        }
        let (fertile, hills) = (free(Terrain::Fertile), free(Terrain::Hills));
        self.strip(FIRST, WorldId::Desert, [fertile, buried, BASE], None);
        let gate = Some((ColonyEvent::Jailbreak, 0));
        let plots = [BASE, hills, fertile];
        self.strip(SECOND, WorldId::PenalColony, plots, gate);
    }

    /// A plot under creepers, and one under lava.
    pub fn jungle_and_lava(&mut self) {
        let fertile = free(Terrain::Fertile);
        let power = worked(Terrain::Flat, Good::Power, 0);
        let vines = Some((ColonyEvent::Overgrowth, 2));
        self.strip(FIRST, WorldId::Jungle, [fertile, BASE, power], vines);
        let alloy = worked(Terrain::Hills, Good::Alloy, 0);
        let lava = Some((ColonyEvent::Eruption, 2));
        self.strip(SECOND, WorldId::Volcanic, [fertile, BASE, alloy], lava);
    }

    /// A frozen plot away from the vent, and a crater beside a greenhouse.
    pub fn ice_and_asteroid(&mut self) {
        let alloy = worked(Terrain::Hills, Good::Alloy, 0);
        let frost = Some((ColonyEvent::DeepFreeze, 2));
        let plots = [free(Terrain::Fertile), BASE, alloy];
        self.strip(FIRST, WorldId::IceMoon, plots, frost);
        let food = worked(Terrain::Flat, Good::Rations, 0);
        let rock = Some((ColonyEvent::Collision, 2));
        let plots = [food, BASE, free(Terrain::Flat)];
        self.strip(SECOND, WorldId::AsteroidBelt, plots, rock);
    }

    /// Three plots of a world side by side under its name, once this event has struck the
    /// one in a column.
    fn strip(
        &mut self,
        top: usize,
        world: WorldId,
        plots: [Plot; 3],
        event: Option<(ColonyEvent, u8)>,
    ) {
        let name = match event {
            Some((ColonyEvent::Flood, _)) => "After a flood",
            _ => world.name(),
        };
        self.print((4, top), name, self.art.book.ink);
        let rows = colony::strip_rows(self.size, world, plots, event);
        let palette = colony::palette(self.art, world);
        self.paint.stamp(self.at((4, top + 7)), &rows, &palette);
    }
}
