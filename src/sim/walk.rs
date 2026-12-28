//! Walking: where a cat is, which way it is going, and one tick of movement.

use serde::{Deserialize, Serialize};

/// The side of a plot, in pixels.
pub const PLOT: i32 = 16;
/// How many plots the map is across.
pub const COLUMNS: i32 = 9;
/// How many plots the map is down.
pub const ROWS: i32 = 5;
/// How many position units make one pixel.
pub const SUBPIXELS: i32 = 256;
/// Width of the world view, in pixels.
pub const VIEW_WIDTH: i32 = COLUMNS * PLOT;
/// Height of the world view, in pixels.
pub const VIEW_HEIGHT: i32 = ROWS * PLOT;

/// A diagonal step's share of the speed on each axis: 181/256 is 1/sqrt(2).
const DIAGONAL: i32 = 181;

/// One of the eight ways a cat can walk.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Direction {
    /// Up the screen.
    North,
    /// Up and right.
    NorthEast,
    /// Right.
    East,
    /// Down and right.
    SouthEast,
    /// Down the screen.
    South,
    /// Down and left.
    SouthWest,
    /// Left.
    West,
    /// Up and left.
    NorthWest,
}

impl Direction {
    /// The direction with these signs on each axis, x growing rightward and y
    /// downward, or `None` when both are zero.
    #[must_use]
    pub const fn from_axes(x: i32, y: i32) -> Option<Self> {
        match (x.signum(), y.signum()) {
            (0, -1) => Some(Self::North),
            (1, -1) => Some(Self::NorthEast),
            (1, 0) => Some(Self::East),
            (1, 1) => Some(Self::SouthEast),
            (0, 1) => Some(Self::South),
            (-1, 1) => Some(Self::SouthWest),
            (-1, 0) => Some(Self::West),
            (-1, -1) => Some(Self::NorthWest),
            _ => None,
        }
    }

    /// The sign of this direction on each axis, x growing rightward and y
    /// downward.
    #[must_use]
    pub const fn axes(self) -> (i32, i32) {
        match self {
            Self::North => (0, -1),
            Self::NorthEast => (1, -1),
            Self::East => (1, 0),
            Self::SouthEast => (1, 1),
            Self::South => (0, 1),
            Self::SouthWest => (-1, 1),
            Self::West => (-1, 0),
            Self::NorthWest => (-1, -1),
        }
    }

    /// The sign of each axis that `now` pushes along and `before` did not.
    pub(in crate::sim) fn pressed(before: Option<Self>, now: Option<Self>) -> (i32, i32) {
        let axes = |way: Option<Self>| way.map_or((0, 0), Self::axes);
        let (before, now) = (axes(before), axes(now));
        let new = |before, now| if now == before { 0 } else { now };
        (new(before.0, now.0), new(before.1, now.1))
    }
}

/// A point of the world view, in 1/256 of a pixel, y growing downward. A cat
/// is where its feet are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Position {
    /// Distance from the view's left edge.
    pub x: i32,
    /// Distance from the view's top edge.
    pub y: i32,
}

/// How close to the sides and the top of the map a cat walks, in pixels. It
/// leaves room to draw whoever stands there.
const MARGIN: (i32, i32) = (4, 8);

impl Position {
    /// The nearest place to this one where a cat can stand on the map.
    #[must_use]
    pub(in crate::sim) fn on_map(self) -> Self {
        let (side, top) = (MARGIN.0 * SUBPIXELS, MARGIN.1 * SUBPIXELS);
        Self {
            x: self.x.clamp(side, VIEW_WIDTH * SUBPIXELS - side),
            y: self.y.clamp(top, VIEW_HEIGHT * SUBPIXELS - 1),
        }
    }

    /// How far it is from `other`, squared.
    #[must_use]
    pub fn away(self, other: Self) -> i64 {
        let (x, y) = (i64::from(self.x - other.x), i64::from(self.y - other.y));
        x * x + y * y
    }

    /// Whether it is no further than `pixels` from `other`.
    #[must_use]
    pub fn is_within(self, other: Self, pixels: u16) -> bool {
        let most = i64::from(pixels) * i64::from(SUBPIXELS);
        self.away(other) <= most * most
    }

    /// Where one tick at `speed` leads. A diagonal covers the same distance as
    /// a straight step.
    #[must_use]
    pub(in crate::sim) fn stepped(self, direction: Direction, speed: u16) -> Self {
        let speed = i32::from(speed);
        let (x, y) = direction.axes();
        let per_axis = if x != 0 && y != 0 {
            (speed * DIAGONAL + SUBPIXELS / 2) / SUBPIXELS
        } else {
            speed
        };
        Self {
            x: self.x + x * per_axis,
            y: self.y + y * per_axis,
        }
    }
}
