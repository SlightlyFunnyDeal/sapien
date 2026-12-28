//! Who and what comes on for the colony's events, and where they are at each
//! moment of a scene.

use std::f32::consts::TAU;

use super::Scene;
use super::belt::HIT;
use crate::game::play::pixels;
use crate::game::ship::{WIDTH, lerp};
use crate::sim::{ColonyEvent, Doors, PlotId, VIEW_HEIGHT, Worker};

/// Something in a scene.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::game) struct Part {
    pub looks: Looks,
    /// The middle of its foot, in the rules' pixels.
    pub feet: (f32, f32),
    pub is_walking: bool,
    /// Whether it faces the other way from how it was drawn.
    pub is_turned: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::game) enum Looks {
    /// The traders' own ship, and one of the raiders'.
    Ship,
    Raider,
    /// A crate of Alloy.
    Crate,
    /// A sign that says nothing.
    Sign,
    Mug,
    /// A rock that comes in, and a piece of one.
    Rock,
    Shard,
    /// A human by their face, out on the map or as large as in the base.
    Outside(usize, Option<Worker>),
    Inside(usize, Option<Worker>),
}

/// What a scene is played with.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::game) struct Props {
    /// The plot of the colony base.
    pub port: PlotId,
    /// The Alloy in the store and the humans in the Depot before it began.
    pub alloy: i32,
    pub depot: i32,
    /// How many humans the Depot has now.
    pub refilled: i32,
    /// Everyone at work and their faces, in the order of their plots.
    pub workers: Vec<(usize, Worker)>,
}

impl Props {
    /// The middle of the base.
    fn base(&self) -> (f32, f32) {
        pixels(self.port.middle())
    }

    const fn doors(&self) -> Doors {
        Doors::of(self.port)
    }
}

/// The most of anything that shows at once.
const CRATES: i32 = 6;
const ARRIVALS: i32 = 7;
const MARCHERS: usize = 8;

/// How far beyond the edge of the map someone is out of sight.
const OFF: f32 = 20.0;
/// How far from the middle of the raid its outer ships are, and from an edge of the
/// map the middle stays, so they are all in sight.
const ABREAST: f32 = 27.0;
const IN_SIGHT: f32 = 36.0;
/// How high a ship is.
const TALL: f32 = 10.0;

/// Everything on the stage now, with what is behind first.
pub(in crate::game) fn parts(scene: Scene, props: &Props) -> Vec<Part> {
    let mut parts = match scene.event() {
        ColonyEvent::RaiderFleet => raid(scene, props),
        ColonyEvent::SupplyShuttle => delivery(scene, props),
        ColonyEvent::UnionDrive => march(scene, props),
        ColonyEvent::HumanHoliday => holiday(scene, props),
        ColonyEvent::SolarFlare
        | ColonyEvent::CropBlight
        | ColonyEvent::GravityQuake
        | ColonyEvent::Flood
        | ColonyEvent::Sandstorm
        | ColonyEvent::Jailbreak
        | ColonyEvent::Overgrowth
        | ColonyEvent::Eruption
        | ColonyEvent::DeepFreeze => Vec::new(),
        ColonyEvent::Collision => crash(scene),
    };
    // Everyone stands in front of whoever is higher up, but a ship is over all
    // and what is carried goes with its bearer.
    parts.sort_by(|one, other| depth(one).total_cmp(&depth(other)));
    parts
}

const fn depth(part: &Part) -> f32 {
    part.feet.1
        + match part.looks {
            Looks::Ship | Looks::Raider | Looks::Rock => 1000.0,
            Looks::Sign | Looks::Mug => 6.0,
            _ => 0.0,
        }
}

fn between(from: (f32, f32), to: (f32, f32), share: f32) -> (f32, f32) {
    (lerp(from.0, to.0, share), lerp(from.1, to.1, share))
}

const fn still(looks: Looks, feet: (f32, f32)) -> Part {
    Part {
        looks,
        feet,
        is_walking: false,
        is_turned: false,
    }
}

/// Three ships come in from the right, stop over the base, or below one at the top of the
/// map, take the Alloy a crate at a time and leave to the left.
fn raid(scene: Scene, props: &Props) -> Vec<Part> {
    let (x, y) = props.base();
    let x = x.clamp(IN_SIGHT, WIDTH - IN_SIGHT);
    let off = |up: f32| {
        let has_sky = y - 25.0 >= TALL;
        if has_sky { y - up } else { y + up + TALL }
    };
    let spots = [
        (x - ABREAST, off(13.0)),
        (x, off(25.0)),
        (x + ABREAST, off(13.0)),
    ];
    let (away, gone) = (1.0 - scene.part(0.0, 0.3), scene.part(0.72, 1.0));
    let across = WIDTH + 2.0 * OFF;
    let ships = spots.map(|(x, y)| {
        let x = x + (away * away - gone * gone) * across;
        still(Looks::Raider, (x, y))
    });
    let crates = (0..props.alloy.min(CRATES)).filter_map(|index| {
        let up = scene.during(0.32 + 0.055 * index as f32, 0.12)?;
        let ship = spots[index as usize % spots.len()];
        Some(still(Looks::Crate, between(props.base(), ship, up)))
    });
    crates.chain(ships).collect()
}

/// A ship sets down on the free side of the base, the right one if both are, and a
/// human walks in for each the Depot gained.
fn delivery(scene: Scene, props: &Props) -> Vec<Part> {
    let (x, y) = props.base();
    let is_right = props.doors().east;
    let (side, room) = if is_right {
        (1.0, WIDTH - x)
    } else {
        (-1.0, x)
    };
    let (away, gone) = (1.0 - scene.part(0.0, 0.28), scene.part(0.8, 1.0));
    let ship = Part {
        is_turned: (gone > 0.0) == is_right,
        ..still(
            Looks::Ship,
            (
                x + side * (27.0 + (away * away + gone * gone) * (room + OFF - 27.0)),
                y + 8.0 - 15.0 * away - 20.0 * gone,
            ),
        )
    };
    let humans = (0..(props.refilled - props.depot).min(ARRIVALS)).filter_map(|index| {
        let walked = scene.during(0.3 + 0.06 * index as f32, 0.2)?;
        let looks = Looks::Outside((props.depot + index) as usize, None);
        Some(Part {
            is_walking: true,
            is_turned: is_right,
            ..still(
                looks,
                between((x + side * 19.0, y + 7.0), (x, y + 7.0), walked),
            )
        })
    });
    humans.chain([ship]).collect()
}

/// Those at work march up to the base from the far side, the left one if both are,
/// every second one with a sign. Without anyone at work a sign has come on its own.
fn march(scene: Scene, props: &Props) -> Vec<Part> {
    let (x, y) = props.base();
    let is_left = props.doors().west;
    let (side, start) = if is_left {
        (-1.0, -10.0)
    } else {
        (1.0, WIDTH + 10.0)
    };
    let head = (x + side * 8.0, (y + 8.5).min(VIEW_HEIGHT as f32));
    let marched = scene.part(0.0, 0.7);
    let x = lerp(start, head.0, marched);
    let sign = |x: f32| still(Looks::Sign, (x + 2.0, head.1 - 4.0));
    if props.workers.is_empty() {
        return vec![sign(head.0)];
    }
    let column = props.workers.iter().take(MARCHERS).enumerate();
    column
        .flat_map(|(index, (face, worker))| {
            let x = x + side * 7.0 * index as f32;
            let human = Part {
                is_walking: marched < 1.0,
                is_turned: !is_left,
                ..still(Looks::Outside(*face, Some(*worker)), (x, head.1))
            };
            let sign = index.is_multiple_of(2).then(|| sign(x));
            [Some(human), sign].into_iter().flatten()
        })
        .collect()
}

/// How many pieces fly off where a rock hits, and how far.
const SHARDS: usize = 8;
const FLUNG: f32 = 22.0;

/// A rock comes in from above, from the side with more room, and breaks on the plot it
/// hits. Without one it goes by.
fn crash(scene: Scene) -> Vec<Part> {
    let hit = scene.happening.struck.first();
    let to = hit.map_or((WIDTH + OFF, VIEW_HEIGHT as f32), |plot| {
        pixels(plot.middle())
    });
    let is_left = to.0 > WIDTH / 2.0;
    let from = (if is_left { -OFF } else { WIDTH + OFF }, -OFF);
    if let Some(gone) = scene.during(0.0, HIT) {
        return vec![still(Looks::Rock, between(from, to, gone))];
    }
    let Some(gone) = scene.during(HIT, 0.25).filter(|_| hit.is_some()) else {
        return Vec::new();
    };
    let pieces = (0..SHARDS).map(|index| {
        let (down, right) = (index as f32 * TAU / SHARDS as f32).sin_cos();
        let far = FLUNG * gone.sqrt();
        still(Looks::Shard, (to.0 + right * far, to.1 + down * far))
    });
    pieces.collect()
}

/// Where those on holiday stand: the first ones at the Milk Bar, and then those
/// it has no room for, in the corridor.
const PLACES: [(f32, f32); 11] = [
    (108.0, 61.0),
    (117.0, 62.0),
    (126.0, 60.5),
    (134.5, 61.5),
    (112.5, 67.5),
    (122.0, 68.0),
    (131.0, 67.0),
    (95.0, 46.0),
    (134.0, 48.0),
    (87.0, 47.0),
    (79.0, 45.0),
];
const AT_THE_BAR: usize = 7;
/// How many are there already, and how far apart the others come in.
const EARLY: usize = 3;
const APART: f32 = 0.07;
/// How far they walk in a scene, and where the bar is at the far end.
const REACH: f32 = 200.0;
const FAR_REACH: f32 = 260.0;
/// How far down the bar's opening is.
const DOOR: f32 = 53.0;

/// Those at work hang out at the Milk Bar. Every second one comes from the left,
/// where both ways in are open, and then faces that way.
fn holiday(scene: Scene, props: &Props) -> Vec<Part> {
    let guests = props.workers.iter().zip(PLACES).enumerate();
    let doors = props.doors();
    let reach = if doors.east { REACH } else { FAR_REACH };
    guests
        .flat_map(|(index, ((face, worker), place))| {
            let faces_left = index % 2 == 1;
            let is_from_left = doors.leads_west(faces_left);
            let walk = index.checked_sub(EARLY).and_then(|late| {
                let gone = scene.done - APART * late as f32;
                along(&way_in(is_from_left, index, place), gone.max(0.0) * reach)
            });
            let is_walking = walk.is_some();
            let is_turned = if is_walking {
                !is_from_left
            } else {
                faces_left
            };
            let human = Part {
                looks: Looks::Inside(*face, Some(*worker)),
                feet: walk.unwrap_or(place),
                is_walking,
                is_turned,
            };
            let has_mug = index < AT_THE_BAR && !is_walking;
            let mug = has_mug.then(|| mug(scene, index, place, is_turned));
            [Some(human), mug].into_iter().flatten()
        })
        .collect()
}

/// The way to a place from one end of the corridor or the other.
fn way_in(is_from_left: bool, index: usize, place: (f32, f32)) -> [(f32, f32); 4] {
    let from = if is_from_left { -OFF } else { WIDTH + OFF };
    let lane = 42.0 + 2.0 * (index % 3) as f32;
    let step = if index < AT_THE_BAR { DOOR } else { lane };
    [(from, lane), (place.0, lane), (place.0, step), place]
}

/// Where someone is who has gone this far along `way`, until they are there.
fn along(way: &[(f32, f32)], mut gone: f32) -> Option<(f32, f32)> {
    way.windows(2).find_map(|leg| {
        let length = (leg[1].0 - leg[0].0).hypot(leg[1].1 - leg[0].1);
        if gone < length {
            return Some(between(leg[0], leg[1], gone / length));
        }
        gone -= length;
        None
    })
}

/// A mug in the hand of someone at the bar, who raises it now and then.
fn mug(scene: Scene, index: usize, (x, y): (f32, f32), is_turned: bool) -> Part {
    let is_raised = ((scene.done * 8.0) as usize + index).is_multiple_of(4);
    let aside = if is_turned { -3.0 } else { 3.0 };
    let lifted = if is_raised { 6.0 } else { 5.0 };
    still(Looks::Mug, (x + aside, y - lifted))
}
