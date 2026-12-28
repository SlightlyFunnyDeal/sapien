//! The base: its rooms, the floor between their walls, and walking on it.

use super::super::port::stroll;
use super::*;

/// A base in the middle of the map.
const OPEN: Doors = Doors {
    west: true,
    east: true,
};

fn is_floor(at: Position) -> bool {
    CORRIDOR.holds(at) || Room::at(at).is_some()
}

/// Walks until the cat stands still, and returns where, or where it was after
/// a minute.
fn walk_on(mut at: Position, way: Direction) -> Position {
    let rules = Rules::standard();
    for _ in 0..1200 {
        let next = stroll(at, way, (rules.walk_speed, &rules), OPEN);
        if next == at {
            break;
        }
        at = next;
    }
    at
}

#[test]
fn rooms_stand_side_by_side_along_the_corridor() {
    for (index, room) in Room::ALL.into_iter().enumerate() {
        let (area, floor) = (room.area(), room.floor());
        assert!(area.left > 0 && area.right() < VIEW_WIDTH);
        assert!(area.top > 0 && area.bottom() < VIEW_HEIGHT);
        assert!(floor.left > area.left && floor.width < area.width);
        // At 150 ms of delay a cat walks on for five pixels.
        assert!(floor.width >= 16, "{room:?}");
        for other in &Room::ALL[index + 1..] {
            let next = other.area();
            let is_apart = room.is_above() != other.is_above() || area.right() < next.left;
            assert!(is_apart, "{room:?} and {other:?}");
        }
    }
}

#[test]
fn every_room_can_be_walked_into_from_the_corridor() {
    for room in Room::ALL {
        let floor = room.floor();
        let way = if room.is_above() {
            Direction::North
        } else {
            Direction::South
        };
        for x in [floor.left, floor.left + floor.width - 1] {
            let door = Position {
                x: x * SUBPIXELS,
                y: CORRIDOR_WAY,
            };
            assert_eq!(Room::at(door), None, "the corridor is no room");
            let inside = walk_on(door, way);
            assert_eq!(Room::at(inside), Some(room));
        }
        let aside = Position {
            x: (floor.left - 1) * SUBPIXELS,
            y: CORRIDOR_WAY,
        };
        assert_eq!(
            Room::at(walk_on(aside, way)),
            None,
            "a wall beside {room:?}"
        );
    }
}

#[test]
fn a_cat_slides_along_a_wall_and_into_the_next_opening() {
    // Up against the wall left of the Power outfitter's opening.
    let room = Room::Outfitter(Good::Power);
    let start = Position {
        x: 29 * SUBPIXELS,
        y: 31 * SUBPIXELS,
    };
    assert_eq!(Room::at(start), None);
    let rules = Rules::standard();
    let slid = (0..3).fold(start, |at, _| {
        stroll(at, Direction::NorthEast, (rules.walk_speed, &rules), OPEN)
    });
    assert!(slid.x > start.x && slid.y >= 30 * SUBPIXELS, "{slid:?}");
    let end = walk_on(start, Direction::NorthEast);
    assert_eq!(Room::at(end), Some(room), "and it stops in the corner");
    assert!((17..=18).contains(&(end.y / SUBPIXELS)), "{end:?}");
    assert_eq!(walk_on(end, Direction::East), end);
}

#[test]
fn no_walk_leaves_the_floor() {
    let rules = Rules::standard();
    let mut state = 11_u32;
    for room in Room::ALL {
        let mut at = room.floor().middle();
        for _ in 0..500 {
            let way = ALL_DIRECTIONS[shift(&mut state) % ALL_DIRECTIONS.len()];
            for _ in 0..8 {
                let next = stroll(at, way, (rules.walk_speed, &rules), OPEN);
                assert!(is_floor(next), "{way:?} from {at:?}");
                let moved = (next.x - at.x).abs().max((next.y - at.y).abs());
                assert!(moved <= Rules::standard().walk_speed.into());
                at = next;
            }
        }
    }
}

#[test]
fn an_end_that_would_lead_off_the_map_is_shut() {
    let ends = |column| {
        let doors = Doors::of(PlotId::at(column, 2));
        (doors.west, doors.east)
    };
    assert_eq!(
        [0, 1, 4, 7, 8].map(ends),
        [
            (false, true),
            (true, true),
            (true, true),
            (true, true),
            (true, false),
        ]
    );
    let both = |column| [true, false].map(|west| Doors::of(PlotId::at(column, 2)).leads_west(west));
    assert_eq!(
        [0, 4, 8].map(both),
        [[false, false], [true, false], [true, true]]
    );
}
