//! The Ice moon's ground: land that a vent has thawed, and the frost of a deep freeze.

use super::Scene;
use super::ground::{ICON, repaint, scatter};
use crate::game::canvas::Canvas;
use crate::game::colony::{GROUND, JOB_INKS, MARK};
use crate::sim::{PLOT, PlotId, VIEW_HEIGHT, VIEW_WIDTH};

// Places are in the rules' pixels, so halving the art keeps every shape. The letters
// are those of the world's tones in `art.ron`.

/// Warm ground and the marks on it.
pub(super) const THAWED: char = 'G';
pub(super) const THAWED_MARK: char = 'M';
/// Frost, the marks under it, where it glints, and an icon under it.
const FROST: char = 'F';
const FROZEN_MARK: char = 'H';
const GLINT: char = 'J';
const NUMB: char = 'K';

/// All of them.
#[cfg(test)]
pub(super) const TONES: [char; 6] = [THAWED, THAWED_MARK, FROST, FROZEN_MARK, GLINT, NUMB];

/// How far the ice reaches over the edge of warm land, along it.
const LEDGE: [i32; 8] = [1, 2, 2, 1, 0, 1, 1, 0];
/// How much later than the first of it the last of the frost comes, in pixels.
const LATE: i32 = 14;

/// Thaws the ground and its marks on every plot that is warm. Ice from the cold ones
/// next to it reaches a little over the edge.
pub(in crate::game) fn thaw(canvas: &mut Canvas, is_warm: impl Fn(PlotId) -> bool) {
    let warm: Vec<bool> = PlotId::all().map(is_warm).collect();
    repaint(canvas, |id, (x, y), ink| {
        let within = [x / 2 % PLOT, y / 2 % PLOT];
        let thawed = match ink {
            GROUND => THAWED,
            MARK => THAWED_MARK,
            _ => return None,
        };
        let is_bare = warm[usize::from(id.0)] && !is_ledge(id, within, &warm);
        is_bare.then_some(thawed)
    });
}

/// Whether ice from a plot next to it covers this place on a plot.
fn is_ledge(id: PlotId, [x, y]: [i32; 2], warm: &[bool]) -> bool {
    let last = PLOT - 1;
    let sides = [
        ((-1, 0), x, y),
        ((1, 0), last - x, y),
        ((0, -1), y, x),
        ((0, 1), last - y, x),
    ];
    sides.into_iter().any(|(way, from_edge, along)| {
        let ice = LEDGE[((along / 2 + i32::from(id.0)) % 8) as usize];
        from_edge < ice && !warm[usize::from(id.next(way).0)]
    })
}

/// Frost from all four edges over the whole map. It melts again but on the plots it
/// struck, where it lies over the icon too.
pub(super) fn frost(scene: Scene, id: PlotId, (x, y): (i32, i32), ink: char) -> Option<char> {
    let across = x.min(VIEW_WIDTH - 1 - x);
    let from_edge = across.min(y).min(VIEW_HEIGHT - 1 - y);
    let late = scatter(x / 2, y / 2) % LATE;
    let reach = (scene.part(0.0, 0.5) * (VIEW_HEIGHT / 2 + LATE) as f32) as i32 - late;
    let melted = (scene.part(0.55, 0.8) * 100.0) as i32;
    let is_melted = scatter(y, x) % 100 < melted && !scene.happening.struck.contains(&id);
    if from_edge >= reach || is_melted {
        return None;
    }
    let row = y / 5;
    let glints = (x - y + 7 * row).rem_euclid(23) == 0 && y % 5 < 4;
    match ink {
        GROUND | THAWED if glints => Some(GLINT),
        GROUND | THAWED => Some(FROST),
        MARK | THAWED_MARK => Some(FROZEN_MARK),
        _ if y % PLOT < ICON / 2 && JOB_INKS.contains(&ink) => Some(NUMB),
        _ => None,
    }
}
