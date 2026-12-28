//! The scenes the ground itself plays: light, brown and water over the map's
//! earth, under the owners' outlines and icons, sand over all of it, and a quake.

use std::sync::LazyLock;

use plurimus::ratatui_core::style::Color;

use super::Scene;
use super::belt::dust;
use super::cover::{creepers, lava};
use super::ice::{THAWED, THAWED_MARK, frost};
use crate::game::art::{self, Art, RIVER};
use crate::game::canvas::Canvas;
use crate::game::colony::{GROUND, JOB_INKS, MARK, SUIT_INKS};
use crate::game::ship::lerp;
use crate::game::sprite::CLEAR;
use crate::sim::{COLUMNS, Colony, ColonyEvent, Doors, Good, Plot, PlotId, ROWS, WorldId};

// Places are in the art's pixels, 32 to a plot, whatever a plot is drawn at.

const SIDE: i32 = 32;
const WIDTH: i32 = COLUMNS * SIDE;
const HEIGHT: i32 = ROWS * SIDE;

/// How often the ground changes while a scene is on, in steps a scene. Ten a
/// second.
const STEPS: f32 = 50.0;

/// What the ground and its marks are where a scene has been. The letters are
/// those of `art.ron`.
type Tone = (char, char);
const LIGHT: Tone = ('W', 'X');
const LIT: Tone = ('Y', 'Z');
pub(super) const BLIGHTED: Tone = ('N', 'O');
const WITHERED: Tone = ('P', 'Q');
const WATER: Tone = ('R', 'T');
/// A blighted plot's icon.
const DULL: char = 'E';
/// Where on its plot the icon ends.
pub(super) const ICON: i32 = 20;

/// How steep the band of light is, across for 100 down, and how wide it and what
/// trails it are.
const SLANT: i32 = 35;
const BAND: i32 = 14;
const TRAIL: i32 = 16;
/// How far the river rises beyond its banks. From any bend that is the plot.
const RISE: f32 = 27.0;
/// Sand in the air, lit and in shadow.
const SAND: [char; 2] = ['s', 't'];
/// How far along a sandstorm is when it is at its thickest, and leaves its dunes.
const BURIAL: f32 = 0.42;
/// Where on the base's plot the light in the tower is.
const LAMP: (f32, f32) = (26.0, 4.0);

/// How far a scene on the ground is, in steps. Without one it doesn't move.
pub(in crate::game) fn step(scene: Option<Scene>) -> Option<(ColonyEvent, u16)> {
    let scene = scene?;
    let event = scene.event();
    match event {
        ColonyEvent::SolarFlare
        | ColonyEvent::CropBlight
        | ColonyEvent::GravityQuake
        | ColonyEvent::Flood
        | ColonyEvent::Sandstorm
        | ColonyEvent::Jailbreak
        | ColonyEvent::Overgrowth
        | ColonyEvent::Eruption
        | ColonyEvent::DeepFreeze
        | ColonyEvent::Collision => Some((event, beat(scene))),
        ColonyEvent::RaiderFleet
        | ColonyEvent::SupplyShuttle
        | ColonyEvent::HumanHoliday
        | ColonyEvent::UnionDrive => None,
    }
}

pub(super) fn beat(scene: Scene) -> u16 {
    (scene.done * STEPS) as u16
}

/// How far the whole map is off its place, in the rules' pixels: a quake sways it
/// to one side and the other, five steps a second.
pub(in crate::game) fn sway(scene: Option<Scene>) -> i8 {
    match shake(scene) {
        Some(beat) => [0, 1, 0, -1][usize::from(beat) % 4],
        None => 0,
    }
}

/// The beat of a quake, while it shakes.
fn shake(scene: Option<Scene>) -> Option<u16> {
    let scene = scene.filter(|it| it.event() == ColonyEvent::GravityQuake && it.done < 0.7);
    scene.map(|it| beat(it) / 2)
}

/// The plots as a scene has them: until a sandstorm is at its thickest, those it
/// buries are as they were.
pub(in crate::game) fn plots(scene: Option<Scene>, colony: &Colony) -> Vec<Plot> {
    let mut plots = colony.plots.clone();
    let is_early = |it: &Scene| it.event() == ColonyEvent::Sandstorm && it.done < BURIAL;
    for id in scene
        .filter(is_early)
        .iter()
        .flat_map(|it| &it.happening.struck)
    {
        if let Some(human) = &mut plots[usize::from(id.0)].human {
            human.is_buried = false;
        }
    }
    plots
}

/// Goes over every pixel of the finished map with the plot it is on, where on the map
/// that is and its letter, for another letter or none.
pub(super) fn repaint(canvas: &mut Canvas, new: impl Fn(PlotId, (i32, i32), char) -> Option<char>) {
    let side = canvas.plot;
    let place = |pixel: usize| (pixel * SIDE as usize / side) as i32;
    for (y, row) in canvas.pixels.iter_mut().enumerate() {
        // Under plots of an odd size the view has a row to spare.
        let down = (y / side).min(ROWS as usize - 1) as u8;
        for (x, ink) in row.iter_mut().enumerate() {
            let id = PlotId::at((x / side) as u8, down);
            *ink = new(id, (place(x), place(y)), *ink).unwrap_or(*ink);
        }
    }
}

/// Lets a scene change the finished map of these plots, with the base on `port`.
pub(in crate::game) fn paint(canvas: &mut Canvas, scene: Scene, plots: &[Plot], port: PlotId) {
    if let Some(beat) = shake(Some(scene)) {
        for (id, plot) in PlotId::all().zip(plots) {
            if plot.job() == Some(Good::Alloy) && (beat + u16::from(id.0)).is_multiple_of(2) {
                canvas.lift_icon(id);
            }
        }
        return;
    }
    if scene.event() == ColonyEvent::Jailbreak && scene.done > 0.05 {
        canvas.open_gate(port, scene.done > 0.12);
    }
    repaint(canvas, |id, at, ink| {
        let plot = plots[usize::from(id.0)];
        // In the rules' pixels.
        let half = (at.0 / 2, at.1 / 2);
        match scene.event() {
            ColonyEvent::Sandstorm => storm(scene, at),
            // Whose plot it is still shows.
            _ if SUIT_INKS.contains(&ink) => None,
            ColonyEvent::Overgrowth => creepers(scene, id, half),
            ColonyEvent::Eruption => lava(scene, id, half),
            ColonyEvent::DeepFreeze => frost(scene, id, half, ink),
            ColonyEvent::Collision => dust(scene, id, half, ink),
            _ => tone(scene, port, (id, plot), at).map(|tone| toned(ink, tone, at.1 % SIDE)),
        }
    });
}

/// A letter of the map, this far down its plot, in another tone. Only a blight
/// reaches the icons, and not the dots under them, which are of the same ink.
fn toned(ink: char, tone: Tone, down: i32) -> char {
    match ink {
        GROUND | THAWED => tone.0,
        MARK | THAWED_MARK => tone.1,
        _ if tone == BLIGHTED && down < ICON && ink == JOB_INKS[Good::Rations as usize] => DULL,
        _ => ink,
    }
}

/// The tone a scene gives the ground of a plot at a place on the map, with the base
/// on `port`.
fn tone(scene: Scene, port: PlotId, plot: (PlotId, Plot), at: (i32, i32)) -> Option<Tone> {
    match scene.event() {
        ColonyEvent::SolarFlare => flare(scene, plot.1, at),
        ColonyEvent::CropBlight => blight(scene, port, plot, at),
        ColonyEvent::Flood => flood(scene, plot.0, at),
        ColonyEvent::Jailbreak => sweep(scene, port, at),
        _ => None,
    }
}

/// A slanted band of light that goes by once. Power plots stay lit behind it.
fn flare(scene: Scene, plot: Plot, (x, y): (i32, i32)) -> Option<Tone> {
    let slant = HEIGHT * SLANT / 100;
    let way = (WIDTH + slant + BAND + TRAIL) as f32;
    let front = (scene.part(0.0, 0.7) * way) as i32;
    // How long ago the front went by, in the pixels it has gone since.
    let since = front - (x + (HEIGHT - y) * SLANT / 100);
    if (0..BAND).contains(&since) {
        return Some(LIGHT);
    }
    let is_lit = since < BAND + TRAIL || plot.job() == Some(Good::Power);
    (since >= BAND && is_lit).then_some(LIT)
}

/// Brown that creeps along a row and stays on what it struck. Without crops it
/// comes along the base's row from the far side, and goes back.
fn blight(
    scene: Scene,
    port: PlotId,
    (id, plot): (PlotId, Plot),
    (x, y): (i32, i32),
) -> Option<Tone> {
    let struck = &scene.happening.struck;
    let (row, x, end) = match struck.first() {
        Some(first) => (first.row(), x, WIDTH),
        None if !Doors::of(port).west => (port.row(), WIDTH - 1 - x, WIDTH - SIDE),
        None => (port.row(), x, i32::from(port.column()) * SIDE),
    };
    // A ragged edge.
    let edge = creep(scene, struck.is_empty(), end) - 6 * (y * 7 / 4 % 3);
    if id.row() != row || x >= edge || plot.terrain.is_none() {
        return None;
    }
    if struck.contains(&id) {
        return Some(BLIGHTED);
    }
    (scene.done < 0.75).then_some(WITHERED)
}

/// Water that rises from the river over its plots.
fn flood(scene: Scene, id: PlotId, (x, y): (i32, i32)) -> Option<Tone> {
    if !scene.happening.struck.contains(&id) {
        return None;
    }
    let (left, right) = BANKS[(y % SIDE) as usize];
    let rise = (scene.part(0.0, 0.6) * RISE) as i32;
    let (within, ripple) = (x % SIDE, y / 4 % 3);
    let is_wet = (left - rise + ripple..=right + rise - ripple).contains(&within);
    // A few waves, as dark as the river's bed.
    let drift = i32::from(beat(scene)) / 3;
    let is_wave = (x + 3 * y + 2 * drift) % 23 < 4 && y % 6 == 0;
    is_wet.then_some(if is_wave { (WATER.1, WATER.1) } else { WATER })
}

/// How far a blight has come on its way to `end`. Without crops it goes back from
/// there.
fn creep(scene: Scene, is_in_vain: bool, end: i32) -> i32 {
    let share = if is_in_vain {
        scene.part(0.0, 0.5) - scene.part(0.5, 0.75)
    } else {
        scene.part(0.0, 0.6)
    };
    // Far enough for the raggedest part of the edge.
    (share * (end + 12) as f32) as i32
}

/// The light from the tower beside the base, which goes over the whole map once:
/// from straight up round to what is right below it.
fn sweep(scene: Scene, port: PlotId, (x, y): (i32, i32)) -> Option<Tone> {
    let turned = scene.during(0.15, 0.8)?;
    let corner = [port.column(), port.row()].map(|at| f32::from(at) * SIDE as f32);
    let from = (corner[0] + LAMP.0, corner[1] + LAMP.1);
    let (right, down) = (x as f32 - from.0, y as f32 - from.1);
    let (sin, cos) = lerp(-100.0, 60.0, turned).to_radians().sin_cos();
    let (along, aside) = (right * cos + down * sin, down * cos - right * sin);
    (along > 0.0 && aside.abs() < 2.0 + along / 9.0).then_some(LIGHT)
}

/// Sand that blows over everything from the left: streaks, each row of them at a
/// pace of its own.
fn storm(scene: Scene, (x, y): (i32, i32)) -> Option<char> {
    if scene.done >= 0.9 {
        return None;
    }
    let row = y / 2;
    let ragged = scatter(row, 0) % 48;
    let way = (WIDTH + 48) as f32;
    let front = (scene.part(0.0, 0.35) * way) as i32 - ragged;
    let rear = (scene.part(0.5, 0.9) * way) as i32 - ragged;
    let blown = x - i32::from(beat(scene)) * (12 + scatter(row, 1) % 10);
    let grain = scatter(row, blown.div_euclid(20));
    let is_sand = (rear..front).contains(&x) && grain % 8 < 5;
    is_sand.then(|| SAND[usize::from(grain % 8 < 2)])
}

/// A number for a place that looks like chance and is always the same.
pub(super) const fn scatter(row: i32, place: i32) -> i32 {
    let mixed = (row.wrapping_mul(7_919) ^ place.wrapping_mul(104_729)).wrapping_mul(31_337);
    (mixed ^ (mixed >> 13)) & 0xffff
}

/// The first and the last pixel of the river's bed in each row of a plot.
static BANKS: LazyLock<Vec<(i32, i32)>> = LazyLock::new(|| {
    let is_bed = |ink| ink != CLEAR;
    let banks = |row: &str| Some((row.find(is_bed)? as i32, row.rfind(is_bed)? as i32));
    RIVER.lines().filter_map(banks).collect()
});

/// The colours of the tones on this world.
pub(in crate::game) fn palette(art: &Art, world: WorldId) -> Vec<(char, Color)> {
    art::palette(&art.field(world).tones)
}

#[cfg(test)]
mod tests {
    use super::super::{belt, ice};
    use super::*;
    use crate::sim::World;

    #[test]
    fn every_tone_a_world_has_use_for_has_a_colour_of_its_own() {
        for world in WorldId::ALL {
            let palette = palette(&Art::standard(), world);
            let all = [LIGHT, LIT, BLIGHTED, WITHERED].map(|tone| [tone.0, tone.1]);
            let deck = World::of(world).events;
            let own = deck.iter().flat_map(|(event, _)| match event {
                ColonyEvent::Flood => vec![WATER.0, WATER.1],
                ColonyEvent::Sandstorm => SAND.to_vec(),
                // Where frost falls there is warm land too.
                ColonyEvent::DeepFreeze => ice::TONES.to_vec(),
                // Where rocks fall there is space.
                ColonyEvent::Collision => belt::TONES.to_vec(),
                _ => Vec::new(),
            });
            let inks: Vec<_> = all.into_iter().flatten().chain([DULL]).chain(own).collect();
            assert_eq!(palette.len(), inks.len(), "{world:?}");
            for (at, ink) in inks.iter().enumerate() {
                let colour = |ink| palette.iter().find(|(own, _)| *own == ink).unwrap().1;
                assert!(
                    inks[..at]
                        .iter()
                        .all(|other| colour(*other) != colour(*ink)),
                    "{world:?}: {ink}"
                );
            }
        }
    }
}
