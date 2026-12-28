//! After a game on a server: another one with the same people, or the way out.

use super::cue::{count, volumes};
use super::ending::bottom_line;
use super::form::{playing, run};
use super::lounge::{picture, room};
use super::online::{
    FRIEND, ME, app_for, at_table, begin, friend, go_to, goes_on, named, pass, ruled, short,
};
use super::saves::{Drawer, game};
use super::*;
use crate::game::Effect;
use crate::game::lounge::Line;
use crate::game::menu::Entry;
use crate::game::online::Online;
use crate::game::online::form::Field;
use crate::game::phrases::Speaker;
use crate::host::hall::Hall;
use crate::host::{Choice, Denial, Far, News, Phrase, ServerMsg};
use crate::sim::Race;

/// A hall in which a game has one round.
fn hall() -> Hall {
    ruled(short())
}

/// Presses Space for a friend until the game is over, and shows it to them only.
pub(super) fn finish(hall: &Hall, friend: &mut Far) {
    let kept = hall.kept().len();
    while hall.kept().len() == kept {
        friend.say(Input::Act, 0);
        friend.pass(TICK);
        let last = friend.next(&Rules::standard()).pop();
        last.inspect(|update| friend.say(Input::Act, update.view.tick));
        hall.tick();
    }
}

/// The final standings of a game with a friend, and what the friend sees it with.
fn ended() -> (Hall, App, Far) {
    let hall = hall();
    let (mut app, mut friend) = at_table(&hall, SMALLEST, "");
    while view(&app).phase != Phase::Over {
        press_key(&mut app, character(' '));
        goes_on(&app, &hall, &mut friend);
    }
    pass(&mut app, &hall, 3);
    assert_eq!(menu(&app), Menu::Playing);
    (hall, app, friend)
}

/// Who says something on the screen.
fn speakers(app: &mut App) -> Vec<usize> {
    let all = 0..SEATS;
    all.filter(|who| picture(app, Speaker(*who)).is_some())
        .collect()
}

/// Goes on from the final standings, past the humans' moment.
fn go_on(app: &mut App, key: Key) {
    press_key(app, character(' '));
    assert_eq!(menu(app), Menu::Playing);
    press_key(app, key);
}

#[test]
fn space_leads_from_the_standings_to_the_people_who_wait_for_another() {
    let (hall, mut app, _friend) = ended();
    let first = view(&app);
    go_on(&mut app, character(' '));
    assert!(matches!(menu(&app), Menu::Lounge(Line::Ready, _)));
    assert_eq!(room(&app).people.len(), 2);
    assert!(composed_frame(&app).contains("READY"));
    go_to(&mut app, Line::Mode);
    press_key(&mut app, Key::ArrowRight);
    begin(&mut app);
    pass(&mut app, &hall, 3);
    assert_eq!(menu(&app), Menu::Playing);
    let next = view(&app);
    assert_eq!(next.colony.round, 0);
    assert_eq!(next.people, [true, true, false, false]);
    assert_ne!(next.colony.plots, first.colony.plots);
    assert_eq!(game(&app).rules().rounds, Rules::standard().rounds);
}

#[test]
fn how_it_ended_is_seen_also_when_the_room_is_heard_of_at_once() {
    let hall = hall();
    let mut app = app_for(&hall, None, SMALLEST);
    pass(&mut app, &hall, 3);
    begin(&mut app);
    pass(&mut app, &hall, 3);
    // On a slow machine four ticks go by for each frame.
    while hall.kept().is_empty() {
        press_key(&mut app, character(' '));
        (0..4).for_each(|_| hall.tick());
    }
    hall.tick();
    updates(&mut app, 12);
    assert_eq!(menu(&app), Menu::Playing);
    assert_eq!(view(&app).phase, Phase::Over);
}

#[test]
fn esc_leads_from_them_to_the_title_and_their_chair_is_free() {
    let (hall, mut app, _friend) = ended();
    press_key(&mut app, Key::Escape);
    assert!(is_title(&app) && open(&app) == Open::Nothing);
    assert!(!game(&app).is_far());
    assert_eq!(app.world().resource::<Online>().left(), None);
    pass(&mut app, &hall, 5);
    assert!(is_title(&app), "nothing brings them back");
}

#[test]
fn whoever_still_reads_is_taken_along_when_the_next_begins() {
    let (hall, mut app, mut friend) = ended();
    // The first of them has the word, and that is the player. So they leave the room to
    // the friend, and come back to it as the last.
    hall.cut(ME, true);
    for _ in 0..120 {
        friend.pass(TICK);
        hall.tick();
    }
    hall.cut(ME, false);
    pass(&mut app, &hall, 3);
    assert_eq!(view(&app).phase, Phase::Over, "they still read");
    press_key(&mut app, character('?'));
    let launches = count(&app, Effect::Launch);
    friend.choose(Choice::Mode, false);
    friend.start();
    // A frame is shorter than a tick, so nothing comes in the second.
    hall.tick();
    updates(&mut app, 2);
    pass(&mut app, &hall, 2);
    assert_eq!(menu(&app), Menu::Playing);
    assert_ne!(view(&app).phase, Phase::Over);
    assert_eq!(view(&app).colony.round, 0);
    assert!(
        matches!(open(&app), Open::Manual { .. }),
        "nothing is closed"
    );
    assert_eq!(count(&app, Effect::Launch), launches + 1);
    assert_eq!(game(&app).rules().rounds, Rules::standard().rounds);
}

#[test]
fn space_leads_to_the_title_if_the_server_has_closed_the_room() {
    let (hall, mut app, _friend) = ended();
    hall.tell(ME, News::Said(ServerMsg::Denied(Denial::Closing)));
    pass(&mut app, &hall, 2);
    assert!(bottom_line(&app).contains("The colony"), "how it ended");
    go_on(&mut app, character(' '));
    assert!(is_title(&app));
}

#[test]
fn what_is_said_over_the_standings_is_heard_there() {
    let (hall, mut app, mut friend) = ended();
    let calls = count(&app, Effect::Call(Race::Void));
    friend.speak(Phrase::Mine);
    pass(&mut app, &hall, 3);
    assert_eq!(count(&app, Effect::Call(Race::Void)), calls + 1);
    assert_eq!(speakers(&mut app), [1]);
    // It is not said again in the room.
    go_on(&mut app, character(' '));
    pass(&mut app, &hall, 2);
    assert_eq!(count(&app, Effect::Call(Race::Void)), calls + 1);
}

#[test]
fn whoever_speaks_over_the_standings_is_known_by_the_seat_they_had() {
    let (hall, mut app, mut friend) = ended();
    // Somebody new has no seat there, and a friend in a bot's suit is no bot.
    let mut other = named(&hall, FRIEND + 1, Suit::Green, "");
    other.speak(Phrase::Meow);
    pass(&mut app, &hall, 3);
    assert_eq!(speakers(&mut app), []);
    friend.choose(Choice::Suit, false);
    friend.speak(Phrase::Mine);
    pass(&mut app, &hall, 3);
    assert_eq!(speakers(&mut app), [1]);
    let calls = volumes(&app, Effect::Call(Race::Void));
    assert_eq!(calls.last(), Some(&50));
    go_on(&mut app, character(' '));
    assert_eq!(room(&app).people[1].cat.suit, Suit::Purple);
}

#[test]
fn a_game_that_ends_while_the_line_is_cut_leads_to_the_room_and_is_not_left() {
    let (hall, drawer) = (hall(), Drawer::default());
    let mut app = playing(&hall, &drawer);
    let mut friend = friend(&hall, FRIEND, Suit::Blue);
    pass(&mut app, &hall, 3);
    hall.cut(ME, true);
    press_key(&mut app, Key::Escape);
    finish(&hall, &mut friend);
    updates(&mut app, 3);
    assert!(matches!(open(&app), Open::Pause(_)));
    assert!(app.world().resource::<Online>().left().is_some());
    // Another run of the program finds the same.
    let mut other = run(&hall, &drawer, SMALLEST);
    hall.cut(ME, false);
    pass(&mut app, &hall, 3);
    assert!(matches!(menu(&app), Menu::Lounge(..)));
    assert_eq!(open(&app), Open::Nothing);
    assert_eq!(app.world().resource::<Online>().left(), None);

    assert_eq!(menu(&other), Menu::Title(Entry::Online));
    press_key(&mut other, Key::Enter);
    other.update();
    assert_eq!(open(&other), Open::Online(Field::Join));
    press_key(&mut other, Key::Enter);
    pass(&mut other, &hall, 4);
    assert!(matches!(menu(&other), Menu::Lounge(..)));
    assert_eq!(other.world().resource::<Online>().left(), None);
}
