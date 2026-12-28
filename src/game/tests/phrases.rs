//! What people say to each other, as one sees and hears it.

use super::cue::count;
use super::lounge;
use super::online::{FRIEND, at_table, begin, friend, goes_on, hall, pass, ruled, with_friend};
use super::*;
use crate::game::Effect;
use crate::game::lounge::Line;
use crate::game::manual::Topic;
use crate::game::phrases::{AsideCamera, Speaker, worded};
use crate::host::hall::Hall;
use crate::host::{Choice, Far, Phrase};
use crate::sim::Race;
use plurimus::bevy_camera::Camera;

/// The six keys, in the order of the phrases.
fn say(app: &mut App, phrase: Phrase) {
    let digit = phrase as u8 + 1;
    press_key(app, Key::Character(digit.to_string().into()));
}

/// The room with a friend in it, whose race is not the player's.
fn room(size: TerminalSize) -> (Hall, App, Far) {
    let hall = hall();
    let (app, friend) = with_friend(&hall, size, "");
    (hall, app, friend)
}

/// The game the two of them play.
fn table(size: TerminalSize) -> (Hall, App, Far) {
    let hall = hall();
    let (app, friend) = at_table(&hall, size, "");
    (hall, app, friend)
}

/// The pixels a speaker covers with their bubble, if they say something.
fn covers(app: &mut App, who: usize) -> Option<Rect> {
    lounge::picture(app, Speaker(who)).map(|(_, at)| at)
}

#[test]
fn a_digit_says_something_and_the_cat_looks_in_for_three_seconds() {
    let (hall, mut app, _friend) = table(SMALLEST);
    say(&mut app, Phrase::Hurry);
    assert_eq!(covers(&mut app, 0), None, "the server hasn't told of it");
    pass(&mut app, &hall, 3);
    let at = covers(&mut app, 0).expect("they said something");
    assert_eq!(at.bottom(), 80, "over the bottom edge");
    assert!(composed_frame(&app).contains("Any day now."));
    assert_eq!(count(&app, Effect::Call(Race::Orange)), 1);
    assert_eq!(covers(&mut app, 1), None);
    pass(&mut app, &hall, 50);
    assert!(covers(&mut app, 0).is_some());
    pass(&mut app, &hall, 12);
    assert_eq!(covers(&mut app, 0), None);
    assert!(!composed_frame(&app).contains("Any day now."));
}

#[test]
fn a_large_window_has_it_in_our_letters_and_needs_no_camera_for_it() {
    for (size, is_small) in [(SMALLEST, true), (LARGE, false)] {
        let (hall, mut app, mut friend) = table(size);
        friend.speak(Phrase::Away);
        pass(&mut app, &hall, 3);
        let at = covers(&mut app, 1).expect("they said something");
        let middle = usize::from(at.x + at.width / 2);
        let factor = if is_small { 1 } else { 2 };
        assert_eq!(middle, 62 * factor, "in their column of an auction");
        assert_eq!(composed_frame(&app).contains("Litter box."), is_small);
        let mut cameras = app
            .world_mut()
            .query_filtered::<&Camera, With<AsideCamera>>();
        let camera = cameras.single(app.world()).unwrap();
        assert_eq!(camera.is_active, is_small);
    }
}

#[test]
fn it_shows_on_a_summary_and_in_an_auction_at_both_sizes() {
    let mut rules = Rules::standard();
    (
        rules.turn.ticks,
        rules.turn.short_ticks,
        rules.turn.wait_ticks,
    ) = (20, 20, 1);
    for (size, factor) in [(SMALLEST, 1), (LARGE, 2)] {
        let hall = ruled(rules.clone());
        let (mut app, mut friend) = at_table(&hall, size, "");
        let is_summary = |phase: &Phase| matches!(phase, Phase::Standings { .. });
        let is_auction = |phase: &Phase| matches!(phase, Phase::Auction(_));
        for is_on in [is_summary, is_auction] {
            for _ in 0..5000 {
                if is_on(&view(&app).phase) {
                    break;
                }
                app.update();
                goes_on(&app, &hall, &mut friend);
            }
            friend.speak(Phrase::Halfway);
            pass(&mut app, &hall, 3);
            assert!(is_on(&view(&app).phase));
            let at = covers(&mut app, 1).expect("they said something");
            assert_eq!(
                (at.x + at.width / 2, at.bottom()),
                (62 * factor, 80 * factor)
            );
            assert_eq!(composed_frame(&app).contains("Meet me"), factor == 1);
        }
    }
}

#[test]
fn in_the_waiting_room_only_a_bubble_shows_over_the_cushion() {
    let (hall, mut app, mut friend) = room(LARGE);
    friend.speak(Phrase::Adequate);
    pass(&mut app, &hall, 3);
    let large = covers(&mut app, 1).expect("they said something");
    assert!((72..144).contains(&large.x), "over the second cushion");

    let (hall, mut app, mut friend) = room(SMALLEST);
    friend.speak(Phrase::Adequate);
    pass(&mut app, &hall, 3);
    let lying = covers(&mut app, 1).expect("they said something");
    assert_eq!(lying.height, 5, "no cat");
    assert!((36..72).contains(&lying.x), "over the second cushion");
    assert!(composed_frame(&app).contains("Adequate."));
    assert_eq!(count(&app, Effect::Call(Race::Void)), 1);
    friend.choose(Choice::Ready, false);
    pass(&mut app, &hall, 3);
    let standing = covers(&mut app, 1).expect("they still say it");
    assert!(standing.y < lying.y);

    say(&mut app, Phrase::Meow);
    pass(&mut app, &hall, 3);
    assert!(covers(&mut app, 0).is_some());
    assert_eq!(menu(&app), Menu::Lounge(Line::Suit, Cat::default()));
}

#[test]
fn what_was_said_is_not_over_the_next_ones_cushion_once_somebody_leaves() {
    let (hall, mut app, _first) = room(SMALLEST);
    let mut second = friend(&hall, FRIEND + 1, Suit::Green);
    let _third = friend(&hall, FRIEND + 2, Suit::Purple);
    hall.cut(FRIEND, true);
    pass(&mut app, &hall, 80);
    second.speak(Phrase::Mine);
    pass(&mut app, &hall, 3);
    assert!(covers(&mut app, 2).is_some());
    while lounge::room(&app).people.len() == 4 {
        pass(&mut app, &hall, 1);
    }
    assert_eq!(lounge::room(&app).people.len(), 3);
    assert_eq!(covers(&mut app, 2), None, "the third has that one now");
}

#[test]
fn what_was_said_in_the_room_is_over_as_the_game_begins() {
    let (hall, mut app, mut friend) = room(SMALLEST);
    friend.speak(Phrase::Mine);
    pass(&mut app, &hall, 3);
    assert!(covers(&mut app, 1).is_some());
    begin(&mut app);
    pass(&mut app, &hall, 3);
    assert_eq!(menu(&app), Menu::Playing);
    assert_eq!(covers(&mut app, 1), None, "a number is a seat now");
}

#[test]
fn a_row_of_the_pause_box_silences_everybody_else() {
    let (hall, mut app, mut friend) = table(SMALLEST);
    friend.speak(Phrase::Mine);
    pass(&mut app, &hall, 3);
    assert!(covers(&mut app, 1).is_some());
    press_key(&mut app, Key::Escape);
    let at = mark(&mut app, Row::Phrases);
    let moves = count(&app, Effect::Move);
    assert!(composed_frame(&app).contains("> Phrases: on <"));
    press_key(&mut app, character(' '));
    app.update();
    assert_eq!(open(&app), Open::Pause(at), "the box stays");
    assert!(composed_frame(&app).contains("> Phrases: off <"));
    assert_eq!(covers(&mut app, 1), None, "at once");
    assert_eq!(count(&app, Effect::Move), moves + 1);
    press_key(&mut app, Key::Escape);

    assert!(moves > 0, "every row is heard");

    let calls = count(&app, Effect::Call(Race::Void));
    pass(&mut app, &hall, 60);
    friend.speak(Phrase::Mine);
    say(&mut app, Phrase::Meow);
    pass(&mut app, &hall, 3);
    assert_eq!(covers(&mut app, 1), None);
    assert_eq!(count(&app, Effect::Call(Race::Void)), calls);
    assert!(covers(&mut app, 0).is_some(), "one's own still show");
}

#[test]
fn nobody_hears_a_phrase_in_a_game_without_others() {
    for lag in [Duration::ZERO, Duration::from_millis(150)] {
        let mut app = app_with_lag(lag);
        for phrase in Phrase::ALL {
            say(&mut app, phrase);
        }
        updates(&mut app, 10);
        assert!((0..SEATS).all(|who| covers(&mut app, who).is_none()));
        press_key(&mut app, Key::Escape);
        assert!(!composed_frame(&app).contains("Phrases"));
    }
}

#[test]
fn whose_bot_plays_gets_the_chair_back_with_a_digit_and_says_nothing() {
    let (hall, mut app, _friend) = table(SMALLEST);
    let mut play = app.world_mut().resource_mut::<Play>();
    play.stage(|view| view.people[0] = false);
    say(&mut app, Phrase::Meow);
    pass(&mut app, &hall, 4);
    assert_eq!(covers(&mut app, 0), None);
}

#[test]
fn the_manual_has_every_phrase_in_the_order_of_the_keys() {
    let rules = Rules::standard();
    let text = &Topic::WithOthers.text((&rules, &rules))[0];
    let all = Phrase::ALL.map(worded).join(" ");
    assert!(text.starts_with(&format!("1 to 6 say: {all}")), "{text}");
}
