//! The colony base from the inside: a corridor that leads out at its ends, the
//! rooms along it, and the floor between their walls.

use super::colony::{Good, PlotId};
use super::rules::Rules;
use super::walk::Position;
use super::{COLUMNS, Direction, SUBPIXELS, VIEW_WIDTH};

/// Part of the base, in pixels from the top left of the view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Area {
    /// Its left edge.
    pub left: i32,
    /// Its top edge.
    pub top: i32,
    /// How far across it is.
    pub width: i32,
    /// How far down it is.
    pub height: i32,
}

impl Area {
    /// Whether someone who stands here is in it.
    #[must_use]
    pub const fn holds(self, at: Position) -> bool {
        let down = at.y.div_euclid(SUBPIXELS) - self.top;
        self.spans(at.x) && 0 <= down && down < self.height
    }

    /// Whether this distance from the left, in 1/256 of a pixel, is between
    /// its sides.
    #[must_use]
    pub const fn spans(self, x: i32) -> bool {
        let along = x.div_euclid(SUBPIXELS) - self.left;
        0 <= along && along < self.width
    }

    /// Where it ends on the right.
    #[must_use]
    pub const fn right(self) -> i32 {
        self.left + self.width
    }

    /// Where it ends at the foot.
    #[must_use]
    pub const fn bottom(self) -> i32 {
        self.top + self.height
    }

    /// Its middle.
    #[must_use]
    pub const fn middle(self) -> Position {
        Position {
            x: (2 * self.left + self.width) * SUBPIXELS / 2,
            y: (2 * self.top + self.height) * SUBPIXELS / 2,
        }
    }
}

/// The corridor's floor, from one way out to the other. `Doors` says which of
/// them there is.
pub const CORRIDOR: Area = Area {
    left: 0,
    top: 30,
    width: VIEW_WIDTH,
    height: 21,
};

/// How far down the view a cat walks along the corridor, with all of it in
/// there: in from the map, and at the start of a turn.
pub const CORRIDOR_WAY: i32 = 44 * SUBPIXELS;

/// Which ends of the corridor lead out. One that would lead off the map is shut.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Doors {
    /// The left one.
    pub west: bool,
    /// The right one.
    pub east: bool,
}

impl Doors {
    /// How thick the wall across a shut end is, in pixels.
    pub const WALL: i32 = 5;

    /// Those of a base on this plot.
    #[must_use]
    pub const fn of(port: PlotId) -> Self {
        Self {
            west: port.column() > 0,
            east: (port.column() as i32) + 1 < COLUMNS,
        }
    }

    /// Whether someone who wants the left one takes it, or else the right one: the
    /// other when that is shut.
    #[must_use]
    pub const fn leads_west(self, wants_west: bool) -> bool {
        self.west && (wants_west || !self.east)
    }

    /// Where in the corridor a cat can stand.
    pub(in crate::sim) const fn floor(self) -> Area {
        let shut = Self::WALL + CLEARANCE;
        let left = if self.west { 0 } else { shut };
        let right = if self.east { 0 } else { shut };
        Area {
            left,
            width: CORRIDOR.width - left - right,
            ..CORRIDOR
        }
    }
}

/// A room of the base.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Room {
    /// Equips a human for a job.
    Outfitter(Good),
    /// Upgrades a human, for Alloy.
    Vet,
    /// Sells humans.
    Depot,
    /// Sells surveys.
    Survey,
    /// Sells word of how likely an uprising is.
    Informant,
    /// Ends a turn, and pays for the time left.
    MilkBar,
}

/// How far from a wall at its side a cat stays.
const CLEARANCE: i32 = 4;
/// How deep the stalls along the Depot's walls are, with the rail in front.
pub const STALLS: i32 = 6;

impl Room {
    /// Every room: those above the corridor from the left, then those below
    /// it.
    pub const ALL: [Self; 9] = [
        Self::Outfitter(Good::Rations),
        Self::Outfitter(Good::Power),
        Self::Outfitter(Good::Alloy),
        Self::Outfitter(Good::Nepeta),
        Self::Vet,
        Self::Depot,
        Self::Survey,
        Self::Informant,
        Self::MilkBar,
    ];

    /// What is between its walls.
    #[must_use]
    pub const fn area(self) -> Area {
        let (left, width) = match self {
            Self::Outfitter(job) => (5 + 27 * job as i32, 26),
            Self::Vet => (113, 26),
            Self::Depot => (5, 42),
            Self::Survey => (49, 26),
            Self::Informant => (77, 24),
            Self::MilkBar => (103, 36),
        };
        let (top, height) = if self.is_above() { (5, 23) } else { (52, 24) };
        Area {
            left,
            top,
            width,
            height,
        }
    }

    /// Whether it is on the corridor's upper side.
    #[must_use]
    pub const fn is_above(self) -> bool {
        matches!(self, Self::Outfitter(_) | Self::Vet)
    }

    /// Where a cat can stand in it: from the corridor through its opening, as
    /// far as what stands along its back wall.
    #[must_use]
    pub const fn floor(self) -> Area {
        let area = self.area();
        let aside = match self {
            Self::Depot => STALLS + CLEARANCE,
            _ => CLEARANCE,
        };
        let (top, height) = if self.is_above() {
            (17, CORRIDOR.top - 17)
        } else {
            (CORRIDOR.bottom(), 67 - CORRIDOR.bottom())
        };
        Area {
            left: area.left + aside,
            top,
            width: area.width - 2 * aside,
            height,
        }
    }

    /// The room someone who stands here is in.
    #[must_use]
    pub fn at(point: Position) -> Option<Self> {
        Self::ALL.into_iter().find(|room| room.floor().holds(point))
    }
}

impl Rules {
    /// Whether anybody can go into this room. Without Nepeta the two that are for it are
    /// shut.
    #[must_use]
    pub const fn is_open(&self, room: Room) -> bool {
        !matches!(room, Room::Outfitter(Good::Nepeta) | Room::Survey) || self.has_nepeta
    }
}

/// Where one tick of walking leads inside a base with these doors. A step into a
/// wall slides along it, and a shut room is all wall.
pub(in crate::sim) fn stroll(
    from: Position,
    way: Direction,
    (speed, rules): (u16, &Rules),
    doors: Doors,
) -> Position {
    let to = from.stepped(way, speed);
    let along = [
        to,
        Position { y: from.y, ..to },
        Position { x: from.x, ..to },
    ];
    let is_floor = |at: &Position| {
        doors.floor().holds(*at) || Room::at(*at).is_some_and(|room| rules.is_open(room))
    };
    along.into_iter().find(is_floor).unwrap_or(from)
}
