//! What a room puts up with from people who are there and do nothing, or far too much.

use super::*;
use crate::sim::{Difficulty, Mode, Opening};

const ME: Who = Who([0; 32]);
const STOP: Input = Input::Walk(None);

/// A room with one person in it, whose game has begun.
fn alone() -> Room {
    let opening = Opening {
        world: WorldId::Temperate,
        difficulty: Difficulty::Standard,
        mode: Mode::Quick,
    };
    let mut room = Room::new(Code::nth(7), opening, Rules::standard(), 7);
    let cat = Cat {
        race: Race::Stray,
        suit: Suit::Red,
    };
    room.enter(ME, Name::NONE, cat).unwrap();
    room.hear(ME, &ClientMsg::Start);
    room.tick();
    room
}

#[test]
fn a_game_whose_people_are_there_and_press_nothing_is_given_up_after_half_an_hour() {
    let mut room = alone();
    // Their line says where they are by itself.
    let mut idle = |ticks: u64| {
        for at in 0..ticks {
            room.hear(ME, &ClientMsg::At(at));
            room.tick();
        }
        let is_done = room.is_done();
        room.hear(ME, &ClientMsg::Input(STOP, ticks));
        is_done
    };
    assert!(!idle(35_990));
    assert!(!idle(35_990), "a key counts from the start again");
    assert!(idle(36_010));
}

#[test]
fn nobody_can_make_a_games_log_as_long_as_they_like() {
    let is_heard_after = |words: usize| {
        let mut room = alone();
        for _ in 0..words {
            room.hear(ME, &ClientMsg::Input(STOP, 0));
        }
        for _ in 0..50 {
            room.tick();
        }
        room.hear(ME, &ClientMsg::Input(Input::Incite, 0));
        room.tick();
        // It is in there somewhere if it was heard.
        format!("{room:?}").contains("Incite")
    };
    assert!(is_heard_after(49_000));
    assert!(!is_heard_after(50_000));
}
