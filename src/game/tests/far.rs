//! A game that is far away: what answers at once, and what goes on without its player.

use super::opening::asked;
use super::saves::{Drawer, game, run_away};
use super::*;
use crate::game::menu::Entry;
use crate::game::{Item, Shelf};
use bevy_time::TimeUpdateStrategy;
use plurimus::testing::send_focus;

const AWAY: Duration = Duration::from_millis(200);

/// Where your cat stands, in 1/256 of a pixel.
fn place(app: &App) -> Place {
    your_turn(app).place
}

/// How many frames go by until `look` sees something else.
pub(super) fn frames_until<T: PartialEq>(app: &mut App, look: impl Fn(&App) -> T) -> u32 {
    let before = look(app);
    (1..100)
        .find(|_| {
            app.update();
            look(app) != before
        })
        .expect("it never changed")
}

#[test]
fn your_cat_answers_at_once_however_far_the_game_is() {
    let [here, away] = [Duration::ZERO, AWAY].map(|lag| {
        let mut app = app_with_lag(lag);
        leave_table(&mut app);
        updates(&mut app, 10);
        write_key(&mut app, Key::ArrowLeft);
        let box_moves = frames_until(&mut app, |app| game(app).cursor(SEAT));
        write_release(&mut app, Key::ArrowLeft);
        run_until(
            &mut app,
            |phase| matches!(phase, Phase::Turn(turn) if turn.seat == SEAT && turn.reading == 0),
        );
        updates(&mut app, 10);
        write_key(&mut app, Key::ArrowLeft);
        let cat_walks = frames_until(&mut app, place);
        updates(&mut app, 10);
        write_release(&mut app, Key::ArrowLeft);
        app.update();
        let stands = place(&app);
        updates(&mut app, 20);
        assert_eq!(place(&app), stands, "nor does it walk on");
        (box_moves, cat_walks)
    });
    assert_eq!((here, away), ((1, 1), (1, 1)));
}

#[test]
fn a_game_far_away_goes_on_under_a_box_and_your_cat_stands() {
    let mut app = app_with_lag(AWAY);
    until_your_turn(&mut app);
    write_key(&mut app, Key::ArrowLeft);
    updates(&mut app, 10);
    assert_eq!(view(&app).walking, Some(Direction::West));

    press_key(&mut app, Key::Escape);
    updates(&mut app, 2);
    let (before, stands) = (view(&app), place(&app));
    assert_eq!(before.walking, None);
    assert!(says(&mut app, "The colony goes on without you."));
    assert!(says(&mut app, "YOUR TURN"), "it is not paused");
    updates(&mut app, 20);
    assert_eq!(view(&app).tick, before.tick + 20);
    assert_eq!(place(&app), stands);

    press_key(&mut app, Key::Escape);
    updates(&mut app, 3);
    assert_ne!(place(&app), stands, "the key is still down");
}

#[test]
fn a_window_too_small_or_another_in_front_does_not_hold_a_game_far_away() {
    for lag in [Duration::ZERO, AWAY] {
        let mut app = app_with_lag(lag);
        until_your_turn(&mut app);
        let is_far = !lag.is_zero();
        let before = view(&app).tick;
        app.insert_resource(TerminalSize::new(80, 24));
        updates(&mut app, 20);
        assert_eq!(view(&app).tick > before, is_far);
        app.insert_resource(SMALLEST);
        app.update();
        send_focus(&mut app, false);
        app.update();
        assert_eq!(open(&app) == Open::Nothing, is_far);
    }
}

#[test]
fn bots_far_away_can_not_be_told_to_hurry() {
    for (lag, speed) in [(Duration::ZERO, 2), (AWAY, 1)] {
        let mut app = app_with_lag(lag);
        until_a_rivals_turn(&mut app);
        press_key(&mut app, character('f'));
        assert_eq!(game(&app).speed, speed);
    }
}

#[test]
fn the_music_plays_on_under_a_box_where_the_game_does() {
    for (lag, is_held) in [(Duration::ZERO, true), (AWAY, false)] {
        let mut app = app_with_lag(lag);
        until_your_turn(&mut app);
        asked(&mut app);
        press_key(&mut app, Key::Escape);
        let silences = if is_held { vec![None] } else { vec![] };
        assert_eq!(asked(&mut app), silences);
    }
}

#[test]
fn a_press_while_the_window_is_too_small_is_not_played_once_it_grows() {
    for lag in [Duration::ZERO, AWAY] {
        let mut app = app_with_lag(lag);
        leave_table(&mut app);
        reports_releases(&mut app, false);
        updates(&mut app, 10);
        let before = game(&app).cursor(SEAT);
        app.insert_resource(TerminalSize::new(80, 24));
        app.update();
        press_key(&mut app, Key::ArrowLeft);
        updates(&mut app, 20);
        app.insert_resource(SMALLEST);
        updates(&mut app, 20);
        assert_eq!(game(&app).cursor(SEAT), before);
    }
}

#[test]
fn a_game_goes_by_as_fast_as_time_whatever_a_frame_takes() {
    for lag in [Duration::ZERO, AWAY] {
        let mut app = app_with_lag(lag);
        leave_table(&mut app);
        let before = view(&app).tick;
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            70,
        )));
        updates(&mut app, 100);
        assert_eq!(view(&app).tick - before, 140, "{lag:?}");
    }
}

#[test]
fn a_game_far_away_is_not_kept_and_the_one_that_waits_goes_on_waiting() {
    let drawer = Drawer::default();
    let mut app = saves::play(&drawer);
    updates(&mut app, 20);
    press_key(&mut app, Key::Escape);
    let kept = drawer.read(Item::Game).expect("it was opened over");
    let left = view(&app);
    drop(app);

    let away = Duration::from_millis(150);
    let mut app = run_away(Rules::standard(), &drawer, SMALLEST, away);
    title::mark(&mut app, Entry::Start);
    app.update();
    let line = ending::bottom_line(&app);
    assert!(!line.contains("replaces"), "{line}");
    launch(&mut app);
    land(&mut app);
    leave_table(&mut app);
    assert!(game(&app).is_far());
    leave(&mut app);
    assert_eq!(drawer.read(Item::Game), Some(kept));
    assert_eq!(menu(&app), Menu::Title(Entry::Continue));

    // The one that waited is here, and is held under its box.
    press_key(&mut app, character(' '));
    updates(&mut app, 20);
    assert!(!game(&app).is_far());
    assert_eq!((open(&app), view(&app)), (Open::Pause(0), left));

    press_key(&mut app, Key::Escape);
    leave(&mut app);
    title::mark(&mut app, Entry::Start);
    launch(&mut app);
    assert!(game(&app).is_far(), "new ones still are");
}

#[test]
fn a_game_far_away_that_ends_leaves_what_was_kept() {
    let drawer = Drawer::default();
    drawer.clone().write(Item::Game, &[1, 2, 3]);
    let away = Duration::from_millis(150);
    let mut app = run_away(ending::one_round([1, 2, 3]), &drawer, SMALLEST, away);
    launch(&mut app);
    land(&mut app);
    ending::play_out(&mut app);
    assert_eq!(drawer.read(Item::Game), Some(vec![1, 2, 3]));
}
