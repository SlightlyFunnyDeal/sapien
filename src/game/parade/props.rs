//! What the parade carries, drawn point by point in the smallest view's
//! pixels.

use super::{FEET, POLES, Placed, Prop};

/// The inks of the props: a prod's grip, steel, sparks, the dark links of a
/// chain, wood, cloth, a speech bubble and its dots, and catnip.
pub(in crate::game) const GRIP: char = 'r';
pub(in crate::game) const STEEL: char = 'l';
pub(in crate::game) const SPARK: char = 'z';
pub(in crate::game) const RING: char = 'o';
pub(in crate::game) const WOOD: char = 'w';
pub(in crate::game) const CLOTH: char = 'c';
pub(in crate::game) const BUBBLE: char = 'b';
pub(in crate::game) const DOT: char = 'd';
pub(in crate::game) const LEAF: char = 'g';

type Point = (i32, i32, char);

/// A prod held in a paw at `paw`, reaching for the back of a human whose left
/// edge is at `back`: a little short of it, or touching it in a shower of
/// sparks.
pub(super) fn prod(paw: i32, back: i32, is_jab: bool, ticks: u64) -> Prop {
    let y = FEET - 4;
    let tip = if is_jab { back } else { back - 3 };
    let mut points = vec![(paw, y, GRIP), (paw + 1, y, GRIP)];
    points.extend((paw + 2..tip).map(|x| (x, y, STEEL)));
    if is_jab {
        for (dx, dy) in [(0, 0), (-1, -1), (1, -1), (-1, 1), (1, 1), (0, -2), (0, 2)] {
            points.push((tip + dx, y + dy, SPARK));
        }
        if ticks.is_multiple_of(2) {
            let corners = [(-2, -2), (2, -2), (-2, 2), (2, 2)];
            points.extend(corners.map(|(dx, dy)| (tip + dx, y + dy, SPARK)));
        }
    } else if ticks % 6 < 2 {
        points.push((tip, y, SPARK));
    }
    sketch(&points)
}

/// A collar on each human, the chain sagging from collar to collar, and the
/// lead from the first collar to the paw of the cat in front.
pub(super) fn chain(placed: &[Placed]) -> Prop {
    let neck = FEET - 9;
    let humans = &placed[1..placed.len() - 1];
    let collars = humans
        .iter()
        .flat_map(|human| (2..=4).map(move |x| (human.left + x, neck, STEEL)));
    let mut points: Vec<Point> = collars.collect();
    points.extend(sagging(
        (humans[0].left + 5, neck),
        (placed[0].left + 2, FEET - 4),
    ));
    for pair in humans.windows(2) {
        points.extend(sagging((pair[1].left + 5, neck), (pair[0].left + 1, neck)));
    }
    sketch(&points)
}

/// Links from `from` to `to`, hanging lowest in the middle.
fn sagging((x1, y1): (i32, i32), (x2, y2): (i32, i32)) -> Vec<Point> {
    let span = (x2 - x1).max(1);
    let link = |x: i32| {
        let t = x - x1;
        let sag = 12 * t * (span - t) / (span * span);
        let ink = if x % 2 == 0 { STEEL } else { RING };
        (x, y1 + (y2 - y1) * t / span + sag, ink)
    };
    (x1..=x2).map(link).collect()
}

/// A chair on two poles carried on the shoulders from `back` to `front`, with
/// a canopy over the cat whose left edge is at `seat`.
pub(super) fn litter(back: i32, front: i32, seat: i32) -> Prop {
    let pole = FEET - POLES;
    let (left, right) = (seat - 3, seat + 10);
    let mut points: Vec<Point> = (back..front).map(|x| (x, pole, WOOD)).collect();
    for x in [left, right] {
        points.extend((pole - 12..pole).map(|y| (x, y, WOOD)));
    }
    points.extend((left - 1..=right + 1).map(|x| (x, pole - 13, CLOTH)));
    points.extend((left..=right).step_by(2).map(|x| (x, pole - 12, CLOTH)));
    sketch(&points)
}

/// Three cases stacked on a head whose top row is `head`, each leaning a
/// little further the way the porter sways.
pub(super) fn luggage(left: i32, head: i32, sway: i32) -> Prop {
    let mut points = Vec::new();
    let cases = [(-1, 9, WOOD), (0, 7, CLOTH), (1, 5, STEEL)];
    for (layer, (inset, width, ink)) in (0..).zip(cases) {
        let (x, y) = (left + inset + sway * layer, head - 3 * (layer + 1));
        for row in 0..3 {
            points.extend((x..x + width).map(|x| (x, y + row, ink)));
        }
        points.push((x + width / 2, y, RING));
    }
    sketch(&points)
}

/// A speech bubble whose tail ends at `left` on the row `bottom`, its dots
/// counting up from one to three, again and again.
pub(super) fn bubble(left: i32, bottom: i32, ticks: u64) -> Prop {
    let top = bottom - 3;
    let mut points: Vec<Point> = (left + 1..left + 10).map(|x| (x, top, BUBBLE)).collect();
    points.extend((left..left + 11).map(|x| (x, top + 1, BUBBLE)));
    points.extend((left + 1..left + 10).map(|x| (x, top + 2, BUBBLE)));
    points.extend([(left + 1, bottom, BUBBLE), (left + 2, bottom, BUBBLE)]);
    let dots = 1 + (ticks / 8 % 3) as i32;
    points.extend((0..dots).map(|dot| (left + 3 + 2 * dot, top + 1, DOT)));
    sketch(&points)
}

/// A sprig of catnip whose left edge is at `left` and top at `top`.
pub(super) fn sprig(left: i32, top: i32) -> Prop {
    let leaves = [(0, 0), (2, 0), (1, 1)];
    let mut points: Vec<Point> = leaves.map(|(x, y)| (left + x, top + y, LEAF)).to_vec();
    points.push((left + 1, top + 2, WOOD));
    sketch(&points)
}

/// The smallest picture holding `points`, a later point painted over an
/// earlier one.
fn sketch(points: &[Point]) -> Prop {
    let left = points.iter().map(|p| p.0).min().unwrap_or(0);
    let right = points.iter().map(|p| p.0).max().unwrap_or(0);
    let top = points.iter().map(|p| p.1).min().unwrap_or(0);
    let bottom = points.iter().map(|p| p.1).max().unwrap_or(0);
    let width = (right - left + 1) as usize;
    let mut rows = vec![vec!['.'; width]; (bottom - top + 1) as usize];
    for (x, y, ink) in points {
        rows[(y - top) as usize][(x - left) as usize] = *ink;
    }
    let rows = rows.into_iter().map(String::from_iter).collect();
    Prop { rows, left, top }
}
