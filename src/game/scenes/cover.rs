//! What comes over the plots themselves, inside their owners' outlines: creepers that
//! grow in from the edges of the map, and lava out of a crack.

use super::Scene;
use super::ground::{BLIGHTED, beat, scatter};
use crate::sim::{PLOT, PlotId, VIEW_HEIGHT, VIEW_WIDTH};

// Places are in the rules' pixels, so halving the art keeps every shape. The letters
// are those of `Art::cover`.

/// A creeper's leaves and its stem.
const GREEN: [char; 2] = ['e', 'y'];
/// Lava: where it glows, where it is hot, and what it cools to.
const LAVA: [char; 3] = ['w', 'n', 'z'];

/// How far apart creepers grow, and how much later the last of them comes, in pixels.
const APART: i32 = 8;
const LATE: i32 = 16;
/// How far along the creepers begin to wither, and are gone.
const WITHERS: (f32, f32) = (0.55, 0.8);
/// How long and how high a slab of the crust on lava is.
const SLAB: (i32, i32) = (7, 4);

/// Creepers from all four edges over the whole map. They wither again but for those on
/// the plots it struck, which grow thicker.
pub(super) fn creepers(scene: Scene, id: PlotId, (x, y): (i32, i32)) -> Option<char> {
    let is_struck = scene.happening.struck.contains(&id);
    let come = |across: i32, along: i32, length: i32| {
        let late = scatter(across.div_euclid(APART), along * 2 / length) % LATE;
        let reach = (scene.part(0.0, 0.5) * (length / 2 + LATE) as f32) as i32 - late;
        let is_there = along.min(length - 1 - along) < reach;
        is_there.then(|| creeper(across, along)).flatten()
    };
    let thick = || {
        let is_thick = is_struck && y % PLOT < (scene.part(0.4, 0.7) * PLOT as f32) as i32;
        is_thick.then(|| creeper(x + APART / 2, y + 3)).flatten()
    };
    let grown = come(x, y, VIEW_HEIGHT)
        .or_else(|| come(y, x, VIEW_WIDTH))
        .or_else(thick)?;
    let withered = scene.part(WITHERS.0, WITHERS.1);
    if is_struck || withered <= 0.0 {
        return Some(grown);
    }
    let is_left = scatter(x, y) % 100 >= (withered * 100.0) as i32;
    let brown = if grown == GREEN[0] {
        BLIGHTED.0
    } else {
        BLIGHTED.1
    };
    is_left.then_some(brown)
}

/// What a creeper has here that grows along one axis: a stem that winds, or one of the
/// leaves on either side of it by turns.
fn creeper(across: i32, along: i32) -> Option<char> {
    let phase = along + scatter(across.div_euclid(APART), 7) % 16;
    let turn = phase / 4 % 4;
    let from_stem = across.rem_euclid(APART) - [2, 3, 4, 3][turn as usize];
    let side = if turn % 2 == 0 { from_stem } else { -from_stem };
    match side {
        0 => Some(GREEN[1]),
        1 | 2 if phase % 4 < 2 => Some(GREEN[0]),
        _ => None,
    }
}

/// Lava out of a crack that runs along the plots it struck. It covers them, and cools to
/// a crust with a few seams that glow.
pub(super) fn lava(scene: Scene, id: PlotId, (x, y): (i32, i32)) -> Option<char> {
    let struck = &scene.happening.struck;
    if !struck.contains(&id) {
        return None;
    }
    let along = x - i32::from(struck[0].column()) * PLOT;
    let length = struck.len() as i32 * PLOT;
    let opened = (scene.part(0.0, 0.25) * length as f32) as i32;
    let crack = PLOT / 2 + [0, 1, 2, 1, 0, -1, -2, -1][(along / 2 % 8) as usize];
    // Far enough for the corner that is farthest from the crack.
    let risen = (scene.part(0.25, 0.7) * (PLOT - 2) as f32) as i32 - scatter(x / 2, y / 2) % 3;
    let from_crack = (y % PLOT - crack).abs();
    if along >= opened || from_crack > risen.max(0) {
        return None;
    }
    let row = y.div_euclid(SLAB.1);
    let shifted = x + scatter(row, 3) % SLAB.0;
    let slab = scatter(row, shifted.div_euclid(SLAB.0));
    let is_cool = slab % 100 < (scene.part(0.7, 1.0) * 100.0) as i32;
    let is_seam = y % SLAB.1 == 0 || shifted % SLAB.0 == 0;
    if is_cool {
        let glows = is_seam && slab % 3 == 0;
        return Some(LAVA[if glows { 1 } else { 2 }]);
    }
    // It wells outward from the crack.
    let wave = (2 * from_crack + along / 3 - i32::from(beat(scene)) / 2).rem_euclid(9);
    Some(LAVA[usize::from(from_crack != 0 && wave > 2)])
}
