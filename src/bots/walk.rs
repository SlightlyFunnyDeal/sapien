//! Walking: which way leads somewhere.

use crate::sim::{Direction, Position};

/// The way from one place to another, or `None` when a step of `speed` would
/// go past it.
pub(in crate::bots) fn towards(from: Position, to: Position, speed: u16) -> Option<Direction> {
    let way = |from: i32, to: i32| {
        if (to - from).abs() <= speed.into() {
            0
        } else {
            (to - from).signum()
        }
    };
    Direction::from_axes(way(from.x, to.x), way(from.y, to.y))
}
