//! What ends once everybody has gone on from it.

use super::uprising::is_report;
use super::*;

const TWO: [Seat; SEATS] = [PERSON, PERSON, Seat::Bot, Seat::Bot];

/// Every phase that waits for people, as it is with a while left.
fn all() -> Vec<Phase> {
    let uprising = Uprising {
        stage: UprisingStage::Report { left: 50 },
        loose: Vec::new(),
        hauls: [Haul::default(); SEATS],
    };
    vec![
        Phase::Arrival(Flight { left: 50 }),
        Phase::Departure(Flight { left: 50 }),
        Phase::Standings { left: 50 },
        Phase::Happening { scene: 0, left: 50 },
        Phase::Uprising(uprising),
        Phase::Production(Production {
            shown: 0,
            left: 1,
            reading: Some(50),
        }),
    ]
}

/// A game in `phase`, whose table people have left once.
fn within(phase: &Phase, seats: [Seat; SEATS]) -> Game {
    let mut game = opened(seats, 7);
    game.colony.round = 1;
    game.phase = phase.clone();
    game
}

/// Whether what the game is at is still that kind of phase.
fn is_on(game: &Game, phase: &Phase) -> bool {
    std::mem::discriminant(&game.phase) == std::mem::discriminant(phase)
}

#[test]
fn it_ends_once_every_person_has_gone_on_and_not_before() {
    for phase in all() {
        let mut game = within(&phase, TWO);
        game.step(&[(RIVAL, Input::Act)]);
        // Once is enough, and nobody can do it for somebody else.
        idle(&mut game, 5);
        game.step(&[(RIVAL, Input::Act), (SeatId(2), Input::Act)]);
        assert!(is_on(&game, &phase), "{phase:?}");
        assert_eq!(game.view(YOU).ready, [false, true, true, false]);
        game.step(&[(YOU, Input::Act)]);
        assert!(!is_on(&game, &phase), "{phase:?}");
        assert_eq!(game.view(YOU).ready, [false; SEATS], "the next one is new");
    }
}

#[test]
fn it_ends_by_itself_when_somebody_never_goes_on() {
    for phase in all() {
        let mut game = within(&phase, TWO);
        game.step(&[(RIVAL, Input::Act)]);
        idle(&mut game, 48);
        assert!(is_on(&game, &phase), "{phase:?}");
        idle(&mut game, 1);
        assert!(!is_on(&game, &phase), "{phase:?}");
    }
}

#[test]
fn a_seat_that_a_bot_has_now_is_not_waited_for() {
    for phase in all() {
        let mut game = within(&phase, TWO);
        game.step(&[(RIVAL, Input::Act)]);
        game.seat(YOU, Seat::Bot);
        game.step(&[]);
        assert!(!is_on(&game, &phase), "{phase:?}");
        // And whoever comes has gone on from nothing.
        let mut game = within(&phase, TWO);
        game.step(&[(RIVAL, Input::Act)]);
        game.seat(RIVAL, PERSON);
        game.step(&[(YOU, Input::Act)]);
        assert!(is_on(&game, &phase), "{phase:?}");
    }
}

#[test]
fn bots_alone_let_the_ship_fly_and_read_nothing() {
    for phase in all() {
        let mut game = within(&phase, [Seat::Bot; SEATS]);
        game.step(&[(YOU, Input::Act)]);
        let has_to_be_read = phase.left_to_read().is_some();
        assert_eq!(is_on(&game, &phase), !has_to_be_read, "{phase:?}");
    }
}

#[test]
fn bots_alone_see_an_event_and_a_harvest_out_and_no_more() {
    let mut game = opened([Seat::Bot; SEATS], 7);
    until(&mut game, |phase| matches!(phase, Phase::Turn(_)));
    let mut ticks = [0; 2];
    while !matches!(game.phase, Phase::Auction(_)) {
        ticks[0] += u16::from(matches!(game.phase, Phase::Happening { .. }));
        ticks[1] += u16::from(matches!(game.phase, Phase::Production(_)));
        game.step(&[]);
    }
    let rules = &game.rules.production;
    let harvest = u16::from(game.secrets.most()) * rules.dot_ticks + rules.linger_ticks;
    assert_eq!(ticks, [game.rules.events.ticks, harvest]);
}

#[test]
fn people_can_end_a_scene_before_it_is_over_and_nobody_s_time_to_read_goes_by_in_it() {
    let scene = Phase::Happening { scene: 9, left: 50 };
    let mut game = within(&scene, TWO);
    game.step(&[(RIVAL, Input::Act)]);
    assert_eq!(game.phase, Phase::Happening { scene: 8, left: 50 });
    assert_eq!(game.view(YOU).reading(), None);
    game.step(&[(YOU, Input::Act)]);
    assert!(!is_on(&game, &scene));

    let mut game = within(&scene, TWO);
    idle(&mut game, 10);
    assert_eq!(game.view(YOU).reading(), Some(48));
}

#[test]
fn a_pounce_is_no_word_on_the_report_that_follows() {
    let mut game = within(&all()[4], TWO);
    let Phase::Uprising(uprising) = &mut game.phase else {
        unreachable!()
    };
    uprising.stage = UprisingStage::Dust(2);
    game.step(&[(YOU, Input::Act), (RIVAL, Input::Act)]);
    game.step(&[]);
    assert!(is_report(&game.phase));
    game.step(&[]);
    assert!(is_report(&game.phase), "nobody has read it");
}
