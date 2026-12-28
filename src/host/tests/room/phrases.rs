//! What people say to each other, before a game and in it.

use super::*;

/// How many ticks have to pass until somebody can say something again.
const HUSH: usize = 60;
const WAIT: usize = 5;

/// Everything each of the first `count` people has heard since they were last asked.
fn heard(people: &mut People, count: u8) -> Vec<Vec<(u8, Phrase)>> {
    // An update can wait for a moment until it is shown.
    people.tick(WAIT);
    let heard = |name| std::mem::take(&mut people.of(name).heard);
    (0..count).map(heard).collect()
}

#[test]
fn everybody_hears_it_from_the_seat_it_was_said_at() {
    let mut people = People::playing(3);
    people.of(1).far.speak(Phrase::Mine);
    // Each counts from their own seat.
    let expected = [(1, Phrase::Mine), (0, Phrase::Mine), (3, Phrase::Mine)];
    assert_eq!(heard(&mut people, 3), expected.map(|it| vec![it]));
    assert_eq!(heard(&mut people, 3), vec![vec![]; 3], "once");
}

#[test]
fn before_a_game_it_comes_from_the_one_of_them_who_said_it() {
    let mut people = People::new();
    for (name, suit) in (0..3).zip(Suit::ALL) {
        people.come(name, suit);
    }
    people.of(2).far.speak(Phrase::Hurry);
    people.of(0).far.speak(Phrase::Meow);
    let expected = vec![(0, Phrase::Meow), (2, Phrase::Hurry)];
    assert_eq!(heard(&mut people, 3), vec![expected; 3]);

    // The first leaves in the moment another speaks, who has a new number then.
    people.hall.cut(0, true);
    people.tick(GONE - 1);
    people.of(1).far.speak(Phrase::Away);
    people.tick(2);
    let last = people.of(2).heard.pop();
    assert_eq!(last, Some((0, Phrase::Away)));
}

#[test]
fn nobody_says_more_than_one_thing_in_three_seconds() {
    let mut people = People::playing(2);
    for phrase in Phrase::ALL {
        people.of(0).far.speak(phrase);
    }
    people.of(1).far.speak(Phrase::Meow);
    let expected = vec![(0, Phrase::Meow), (1, Phrase::Meow)];
    assert_eq!(heard(&mut people, 1), [expected], "the other can");
    people.tick(HUSH - WAIT - 1);
    people.of(0).far.speak(Phrase::Mine);
    assert_eq!(heard(&mut people, 1), [vec![]]);
    people.of(0).far.speak(Phrase::Away);
    assert_eq!(heard(&mut people, 1), [vec![(0, Phrase::Away)]]);
}

#[test]
fn whoever_talks_through_two_turns_has_still_missed_them() {
    let mut people = People::playing(2);
    for tick in 0..40_000 {
        if tick % HUSH == 0 {
            people.of(1).far.speak(Phrase::Hurry);
        }
        let view = people.view(0);
        if !view.people[1] {
            return;
        }
        if view.phase.left_to_read().is_some() {
            people.press(0, Input::Act);
        }
    }
    panic!("a bot never had the seat");
}
