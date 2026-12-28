//! The Asteroid belt's ground: a rock for each plot, with stars between them, and what is
//! left where another one has hit.

use super::Scene;
use super::ground::{ICON, repaint, scatter};
use crate::game::canvas::Canvas;
use crate::game::colony::{GROUND, JOB_INKS, MARK};
use crate::sim::{Good, PLOT, PlotId};

// Places are in the rules' pixels, so halving the art keeps every shape. The letters
// are those of the world's tones in `art.ron`.

/// Space, and a star in it.
const SPACE: char = 'U';
const STAR: char = 'V';
/// Dust, the marks under it, and an icon under it or a lamp that is out.
const DUST: char = 'F';
const DUSTY_MARK: char = 'H';
const DARK: char = 'K';
/// All of them.
#[cfg(test)]
pub(super) const TONES: [char; 5] = [SPACE, STAR, DUST, DUSTY_MARK, DARK];
/// The light in a greenhouse, as in the base's windows.
const LAMP: char = 'l';

/// How much of each row of its plot a rock leaves free at one side. Each rock has two of
/// these.
const SIDES: [[i32; 16]; 4] = [
    [16, 3, 2, 1, 1, 0, 0, 1, 2, 2, 1, 1, 2, 4, 6, 9],
    [16, 8, 6, 5, 3, 2, 1, 0, 0, 0, 1, 1, 2, 3, 3, 5],
    [16, 5, 3, 1, 0, 0, 1, 2, 2, 1, 0, 0, 1, 2, 5, 8],
    [16, 6, 5, 3, 2, 2, 1, 1, 0, 0, 0, 2, 3, 4, 6, 7],
];
/// How thick the shadow along the foot of a rock is.
const SHADOW: i32 = 2;

/// How far along the other rock hits, and its dust has settled.
pub(super) const HIT: f32 = 0.25;
const SETTLED: f32 = 0.6;
/// How far the dust gets, which is to the far corner of a plot next to it.
const REACH: f32 = 40.0;
/// The middle of the hole it makes on its plot, and how wide and high that is to each side.
const HOLE: (i32, i32) = (8, 12);
const WIDE: (i32, i32) = (6, 3);

/// Leaves of the finished ground only a rock for each plot.
pub(in crate::game) fn adrift(canvas: &mut Canvas) {
    repaint(canvas, |id, (x, y), ink| {
        if ![GROUND, MARK].contains(&ink) {
            return None;
        }
        let (x, y) = (x / 2, y / 2);
        let (right, down) = (x % PLOT, y % PLOT);
        if !is_rock(id, (right, down)) {
            let is_star = scatter(x, y) % 70 == 0;
            return Some(if is_star { STAR } else { SPACE });
        }
        let is_foot = down > PLOT / 2 && !is_rock(id, (right, down + SHADOW));
        is_foot.then_some(MARK)
    });
}

/// Whether the rock of this plot covers this place on it.
fn is_rock(id: PlotId, (x, y): (i32, i32)) -> bool {
    let free = |salt: i32| {
        let shape = scatter(i32::from(id.0), salt) % SIDES.len() as i32;
        SIDES[shape as usize]
            .get(y as usize)
            .map_or(PLOT, |free| *free)
    };
    x >= free(3) && PLOT - 1 - x >= free(8)
}

/// Dust that spreads from where a rock has hit over every plot it stops. On the one it
/// hit there is a hole, with Nepeta in it if there is any.
pub(super) fn dust(scene: Scene, id: PlotId, (x, y): (i32, i32), ink: char) -> Option<char> {
    let struck = &scene.happening.struck;
    let hit = *struck.first()?;
    if !struck.contains(&id) {
        return None;
    }
    let from = |at: i32, plot: u8, middle: i32| at - i32::from(plot) * PLOT - middle;
    let (right, down) = (from(x, hit.column(), HOLE.0), from(y, hit.row(), HOLE.1));
    let reach = (scene.part(HIT, SETTLED) * REACH) as i32 - scatter(x, y) % 4;
    if right * right + down * down >= reach * reach.max(0) {
        return None;
    }
    let (wide, high) = (right * WIDE.1, down * WIDE.0);
    if wide * wide + high * high < (WIDE.0 * WIDE.1).pow(2) {
        let is_nepeta = scene.has_nepeta && (right + 2 * down).rem_euclid(5) == 0;
        return Some(if is_nepeta {
            JOB_INKS[Good::Nepeta as usize]
        } else {
            DARK
        });
    }
    match ink {
        GROUND => Some(DUST),
        MARK => Some(DUSTY_MARK),
        LAMP => Some(DARK),
        SPACE | STAR => (scatter(y, x) % 6 == 0).then_some(DUST),
        _ if y % PLOT < ICON / 2 && JOB_INKS.contains(&ink) => Some(DARK),
        _ => None,
    }
}
