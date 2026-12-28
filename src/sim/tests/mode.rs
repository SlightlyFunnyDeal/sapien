//! What is different in a game of another mode.

use super::*;
use crate::sim::port::stroll;

/// The rules for a quick game.
fn quick() -> Rules {
    Rules::standard().played(Difficulty::Standard, Mode::Quick)
}

#[test]
fn a_quick_game_changes_only_the_numbers_it_names() {
    let (rules, quick) = (Rules::standard(), quick());
    let mut expected = rules.clone();
    let changes = &rules.modes.quick;
    (expected.rounds, expected.has_nepeta) = (changes.rounds, false);
    expected.unrest.start = changes.unrest;
    expected.unrest.human = changes.human;
    expected.standings.escapee = rules.standings.escapee / 100 * u16::from(changes.escapee);
    expected.standings.grades = changes.grades;
    for race in Race::ALL {
        expected.races[race as usize].purse = match race {
            Race::Persian => 200,
            Race::Stray => -137,
            _ => 0,
        };
    }
    let interest = expected
        .races
        .iter_mut()
        .filter_map(|race| race.interest.as_mut());
    interest.for_each(|it| it.percent = changes.interest);
    let alloy = &mut expected.market.goods[Good::Alloy as usize];
    (alloy.base, alloy.spare_demand) = changes.alloy;
    assert_eq!(quick, expected);
    assert_eq!(quick.rounds, 5);
}

#[test]
fn both_rooms_for_nepeta_are_walls_in_a_quick_game() {
    let doors = Doors {
        west: true,
        east: true,
    };
    let (rules, quick) = (Rules::standard(), quick());
    for room in Room::ALL {
        let floor = room.floor();
        let way = if room.is_above() {
            Direction::North
        } else {
            Direction::South
        };
        let end = |rules: &Rules| {
            let start = Position {
                x: floor.middle().x,
                y: CORRIDOR.middle().y,
            };
            let step = |at, _| stroll(at, way, (rules.walk_speed, rules), doors);
            Room::at((0..200).fold(start, step))
        };
        assert_eq!(end(&rules), Some(room));
        let is_shut = matches!(room, Room::Survey | Room::Outfitter(Good::Nepeta));
        assert_eq!(end(&quick), (!is_shut).then_some(room));
        assert_eq!(quick.is_open(room), !is_shut);
    }
}

#[test]
fn a_cat_shown_ahead_stops_at_the_boards_too() {
    let mut game = Game::new(quick(), &World::of(WorldId::Temperate), [PERSON; SEATS], 7);
    while !matches!(&game.phase, Phase::Turn(turn) if turn.seat == SeatId::FIRST) {
        game.step(&[(SeatId::FIRST, Input::Act)]);
    }
    let mut view = game.view(SeatId::FIRST);
    let start = Position {
        x: Room::Outfitter(Good::Nepeta).floor().middle().x,
        y: CORRIDOR.middle().y,
    };
    let Phase::Turn(turn) = &mut view.phase else {
        unreachable!()
    };
    (turn.reading, turn.place) = (0, Place::Port(start));
    let north = Input::Walk(Some(Direction::North));
    for _ in 0..200 {
        view.foresee([north].into_iter(), &game.rules);
    }
    let Phase::Turn(turn) = &view.phase else {
        unreachable!()
    };
    let Place::Port(at) = turn.place else {
        panic!("it is outside")
    };
    assert!(at.y < start.y, "it walked");
    assert_eq!(Room::at(at), None);
}

#[test]
fn a_rock_leaves_an_empty_hole_where_there_is_no_nepeta() {
    let seats = [PERSON, Seat::Bot, Seat::Bot, Seat::Bot];
    let mut game = Game::new(quick(), &World::of(WorldId::AsteroidBelt), seats, 7);
    until(&mut game, |phase| matches!(phase, Phase::Standings { .. }));
    leave_table(&mut game);
    let hit = own(&mut game, YOU, Terrain::Flat, Some(Good::Power));
    game.colony.holding_mut(YOU).stock = [50, 50, 0, 0];
    game.secrets.deck = vec![ColonyEvent::Collision];
    until(&mut game, |phase| matches!(phase, Phase::Auction(_)));
    let struck = game.colony.happening.clone().unwrap().struck;
    assert_eq!(struck.first(), Some(&hit));
    assert_eq!(game.view(YOU).colony.plot(hit).richness, None);
}
