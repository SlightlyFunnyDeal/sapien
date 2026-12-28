//! A room after its game: who waits there for the next, and that one.

use super::*;

pub(super) fn short() -> Rules {
    let mut rules = Rules::standard();
    rules.modes.quick.rounds = 1;
    rules
}

/// The people of a short game that is over. One left it for good, and another came late.
fn after() -> People {
    let mut people = People::by(short());
    for (name, suit) in (0..3).zip(Suit::ALL) {
        people.come(name, suit);
        people.choose(name, Choice::Ready, false);
    }
    people.tick(1);
    people.of(0).far.start();
    people.tick(2);
    people.hall.cut(1, true);
    people.tick(GONE + 1);
    // They bring the suit of the first of them, and play a bot's cat.
    people.come(5, Suit::Red);
    while people.hall.kept().is_empty() {
        for name in [0, 2] {
            people.press(name, Input::Act);
        }
        // One that is still to be played when the game is over.
        people.of(5).far.say(Input::Act, u64::MAX);
        people.tick(1);
    }
    people.tick(3);
    people
}

fn sitters(people: &mut People, name: u8) -> Vec<(Suit, Race, bool)> {
    let room = people.room(name);
    let sitter = |it: &Sitter| (it.cat.suit, it.cat.race, it.is_ready);
    room.people.iter().map(sitter).collect()
}

#[test]
fn they_all_wait_for_another_one_in_the_suits_they_had() {
    let mut people = after();
    let suit = |people: &mut People, name| people.view(name).colony.cats[0].suit;
    let suits = [0, 2, 5].map(|name| suit(&mut people, name));
    for (you, name) in (0..).zip([0, 2, 5]) {
        assert_eq!(
            people.view(name).phase,
            Phase::Over,
            "how it ended came first"
        );
        let room = people.room(name);
        assert_eq!(
            (room.you, room.code, room.opening),
            (you, Code::nth(7), OPENING)
        );
        let brought = cat(Suit::Red).race;
        let expected = suits.map(|suit| (suit, brought, false));
        assert_eq!(sitters(&mut people, name), expected);
    }
    let mut each = suits.to_vec();
    each.sort_unstable_by_key(|suit| *suit as u8);
    each.dedup();
    assert_eq!(each.len(), 3, "no two in one suit");
    // Whoever left is somebody new.
    people.hall.cut(1, false);
    people.tick(2);
    assert_eq!(people.of(1).far.room().map(|room| room.you), Some(3));
}

#[test]
fn what_they_say_then_comes_from_the_seats_they_had() {
    let mut people = after();
    people.come(7, Suit::Purple);
    people.choose(2, Choice::Suit, false);
    for name in [0, 2, 5, 7] {
        people.of(name).far.speak(Phrase::Meow);
    }
    people.hall.tick();
    // They had the first, the third and the last seat, and each is told from their own.
    let seats = [
        (0, [Some(0), Some(2), Some(3)]),
        (2, [Some(2), Some(0), Some(1)]),
        (5, [Some(1), Some(3), Some(0)]),
    ];
    for (name, seats) in seats {
        let far = &mut people.of(name).far;
        far.pass(TICK);
        let expected = seats.into_iter().chain([None]).zip(0..);
        let expected = expected.map(|(seat, who)| (who, seat.map(SeatId), Phrase::Meow));
        assert_eq!(far.take_heard(), expected.collect::<Vec<_>>());
    }
}

#[test]
fn the_next_game_is_another_one_and_whoever_only_watches_stays() {
    let mut people = after();
    people.choose(2, Choice::Suit, false);
    people.choose(0, Choice::World, false);
    people.tick(2);
    people.of(2).far.start();
    people.tick(2);
    assert!(
        people.of(2).far.room().is_some(),
        "only the first begins it"
    );
    let before = people.view(0);
    people.of(0).far.start();
    people.tick(5);
    let now = people.view(0);
    assert!(now.tick < before.tick && now.colony.round <= 1);
    assert_ne!(now.colony.world, before.colony.world);
    assert_eq!(now.people, [true, true, true, false]);
    assert!(people.of(0).far.room().is_none());
    // What was pressed in the last one and never played is forgotten.
    people.press(5, Input::Act);
    people.tick(3);
    assert_eq!(people.view(5).ready, [true, false, false, false]);
    // Each says where they are, though nobody presses a key.
    people.tick(2 * GONE);
    assert_eq!(people.view(5).people, [true, false, true, true]);
    assert!(people.view(5).tick > GONE as u64);
}

#[test]
fn a_second_game_has_a_seed_of_its_own_and_plays_again_to_the_same_mark() {
    let mut people = after();
    people.of(0).far.start();
    while people.hall.kept().len() < 2 {
        for name in [0, 2, 5] {
            people.press(name, Input::Act);
        }
        people.tick(1);
    }
    let [first, second] = &people.hall.kept()[..] else {
        panic!("there are two");
    };
    assert_ne!(first.log.seed(), second.log.seed());
    let again = second.again(&short());
    assert_eq!(again.mark(), second.mark);
    people.tick(3);
    assert!(
        people.of(0).far.room().is_some(),
        "nobody left, and they are told"
    );
}

#[test]
fn a_room_in_which_a_game_was_played_goes_soon_after_the_last_of_them() {
    let mut people = after();
    people.tick(3 * GONE);
    assert!(!people.is_done(), "they still look at how it ended");
    for name in [0, 2, 5] {
        people.hall.cut(name, true);
    }
    people.tick(GONE - 1);
    assert!(!people.is_done(), "somebody may be back");
    people.tick(1);
    assert!(people.is_done());
}

#[test]
fn a_second_game_stands_still_as_long_as_the_first_did() {
    let mut people = after();
    people.of(0).far.start();
    people.tick(5);
    for name in [0, 2, 5] {
        people.hall.cut(name, true);
    }
    people.tick(3 * GONE);
    assert!(!people.is_done());
}
