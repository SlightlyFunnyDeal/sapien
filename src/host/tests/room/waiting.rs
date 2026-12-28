//! Before a game on a server begins: who is there, and what each of them chooses.

use super::*;

#[test]
fn people_wait_in_the_order_they_came_and_no_two_wear_the_same() {
    let mut people = People::new();
    people.come(3, Suit::Blue);
    assert_eq!(people.waiting(3), (vec![Suit::Blue], 0));
    people.come(1, Suit::Blue);
    people.come(2, Suit::Green);
    let suits = vec![Suit::Blue, Suit::Red, Suit::Green];
    for (name, you) in [(3, 0), (1, 1), (2, 2)] {
        assert_eq!(people.waiting(name), (suits.clone(), you));
    }
    people.of(2).far.start();
    people.of(1).far.start();
    people.tick(5);
    assert!(
        people.hall.look(|room| room.people()).is_none(),
        "not theirs to say"
    );

    // The first of them leaves, and the next may begin.
    people.hall.cut(3, true);
    people.tick(GONE - 3);
    assert_eq!(people.waiting(1).1, 1, "they may be back in a moment");
    people.tick(2);
    assert_eq!(people.waiting(1), (vec![Suit::Red, Suit::Green], 0));
    people.of(1).far.start();
    people.tick(3);
    let seated = people.hall.look(|room| room.people());
    assert_eq!(seated, Some([true, true, false, false]));
    let view = people.view(2);
    let suits = view.colony.cats.map(|cat| cat.suit);
    assert_eq!(suits[0], Suit::Green, "everybody sits in the first seat");
    assert_eq!(view.people, [true, false, false, true]);
    assert_eq!(people.view(1).people, [true, true, false, false]);
    for (name, suit) in [(1, Suit::Red), (2, Suit::Green)] {
        let first = people.of(name).first.clone().unwrap();
        assert_eq!((first.tick, first.colony.cats[0].suit), (0, suit));
    }
}

#[test]
fn everybody_changes_their_own_cat_and_no_two_get_one_suit() {
    let mut people = People::new();
    for (name, suit) in (0..3).zip(Suit::ALL) {
        people.come(name, suit);
    }
    let names: Vec<_> = people.room(1).people.iter().map(|it| it.name).collect();
    assert_eq!(names, [name(0), name(1), name(2)]);

    // Quick presses before any answer all count, and only what is free is worn.
    let suit = |people: &mut People, name| people.waiting(name).0[usize::from(name)];
    people.choose(0, Choice::Suit, false);
    assert_eq!(suit(&mut people, 0), Suit::Purple, "past blue and green");
    people.choose(2, Choice::Suit, true);
    assert_eq!(suit(&mut people, 2), Suit::Red, "past blue");
    people.choose(2, Choice::Suit, false);
    people.choose(1, Choice::Suit, false);
    people.choose(1, Choice::Suit, false);
    let suits = people.waiting(1).0;
    assert_eq!(suits, [Suit::Purple, Suit::Blue, Suit::Green]);

    for _ in 0..3 {
        people.choose(1, Choice::Race, false);
    }
    people.choose(2, Choice::Race, true);
    people.choose(2, Choice::Ready, false);
    let room = people.room(0);
    let races: Vec<_> = room.people.iter().map(|it| it.cat.race).collect();
    assert_eq!(races, [Race::Void, Race::Sphynx, Race::MaineCoon]);
    let are_ready =
        |room: &Waiting| -> Vec<_> { room.people.iter().map(|it| it.is_ready).collect() };
    assert_eq!(are_ready(&room), [false, false, true]);
    people.choose(2, Choice::Ready, true);
    assert_eq!(are_ready(&people.room(0)), [false; 3]);
    people.choose(2, Choice::Ready, true);

    // Four have every suit, so nobody changes theirs.
    people.come(3, Suit::Green);
    let before = people.waiting(3).0;
    people.choose(3, Choice::Suit, false);
    people.choose(0, Choice::Suit, true);
    assert_eq!(people.waiting(3).0, before);

    // A line that was cut, or a new program, finds it all as it was.
    let before = people.room(2);
    people.hall.cut(2, true);
    people.tick(5);
    people.hall.cut(2, false);
    assert_eq!(people.room(2), before);
    people.come(2, Suit::Red);
    assert_eq!(people.room(2), before);

    people.of(0).far.start();
    people.tick(2);
    let cats = people.view(1).colony.cats;
    assert_eq!((cats[0].race, cats[0].suit), (Race::Sphynx, Suit::Blue));
    assert_eq!(cats[1].race, Race::MaineCoon);
}

#[test]
fn only_the_first_of_them_chooses_the_game_and_only_until_it_begins() {
    let mut people = People::new();
    people.come(0, Suit::Red);
    people.come(1, Suit::Blue);
    let all = [Choice::World, Choice::Difficulty, Choice::Mode];
    for what in all {
        people.choose(1, what, false);
    }
    assert_eq!(people.room(1).opening, OPENING);
    people.choose(0, Choice::World, true);
    people.choose(0, Choice::Difficulty, false);
    people.choose(0, Choice::Mode, false);
    let opening = people.room(1).opening;
    assert_eq!(opening.world, WorldId::AsteroidBelt);
    assert_eq!(opening.difficulty, Difficulty::Ruthless);
    assert_eq!(opening.mode, Mode::Campaign);
    for what in all {
        people.choose(0, what, false);
    }
    // How fast bots go is no part of what the rules are told.
    for (who, is_quick) in [(1, false), (0, true), (1, true)] {
        people.choose(who, Choice::Speed, false);
        assert_eq!(people.room(1).is_quick, is_quick);
    }
    let again = people.room(1).opening;
    assert_eq!(again.world, WorldId::Temperate, "round and round");
    assert_eq!(again.difficulty, Difficulty::Lenient);
    assert_eq!(again.mode, Mode::Standard);

    // Once the first has left it is for the next, and what was chosen stays.
    people.hall.cut(0, true);
    people.tick(GONE);
    assert_eq!(people.room(1).opening, again);
    people.choose(1, Choice::World, false);
    people.of(1).far.start();
    people.tick(3);
    let desert = Opening {
        world: WorldId::Desert,
        ..again
    };
    assert_eq!(people.of(1).far.take_opening(), Some(desert));
    assert_eq!(people.of(1).far.room(), None);
    let view = people.view(1);
    assert_eq!(view.colony.world, WorldId::Desert);

    for what in all.into_iter().chain([Choice::Suit, Choice::Race]) {
        people.choose(1, what, false);
    }
    people.tick(3);
    assert_eq!(people.view(1).colony.cats, view.colony.cats);
    assert_eq!(people.view(1).colony.world, view.colony.world);
}

#[test]
fn whoever_comes_back_with_another_name_has_that_one() {
    let mut room = Room::new(Code::nth(7), OPENING, Rules::standard(), SEED);
    let who = Who([1; 32]);
    for at in [1, 2] {
        room.enter(who, name(at), cat(Suit::Red)).unwrap();
        let Some((_, ServerMsg::Waiting(waiting))) = room.tick().pop() else {
            panic!("they are told");
        };
        assert_eq!(waiting.people.len(), 1);
        assert_eq!(waiting.people[0].name, name(at));
    }
}

#[test]
fn bots_go_twice_as_fast_only_where_that_was_chosen() {
    for is_quick in [false, true] {
        let mut people = People::new();
        people.come(0, Suit::Red);
        if is_quick {
            people.choose(0, Choice::Speed, false);
        }
        people.of(0).far.start();
        people.tick(2);
        let is_bots = |view: &View| view.phase.acting().is_some_and(|seat| seat.0 > 0);
        people.until(0, is_bots);
        let before = people.view(0).tick;
        people.tick(20);
        // Looking takes a tick too.
        let ticks = if is_quick { 42 } else { 21 };
        assert_eq!(people.view(0).tick - before, ticks);
        assert!(people.hall.look(|room| room.is_here(Who([0; 32]))));
    }
}
