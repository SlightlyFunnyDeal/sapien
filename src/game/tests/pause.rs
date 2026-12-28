//! The pause box: what opens it, what it holds back and what its rows do.

use super::*;
use crate::game::menu::Entry;
use crate::game::overlay::Boxed;
use bevy_ecs::prelude::With;
use plurimus::testing::send_focus;

#[test]
fn escape_holds_the_game_until_it_is_pressed_again_or_continue_is_chosen() {
    let mut app = app();
    until_your_turn(&mut app);
    for back in [Key::Escape, character(' '), Key::Enter] {
        press_key(&mut app, Key::Escape);
        assert_eq!(open(&app), Open::Pause(0));
        let before = view(&app);
        write_key(&mut app, Key::ArrowDown);
        updates(&mut app, 20);
        assert_eq!(view(&app), before, "no tick, and no key gets through");
        assert_eq!(open(&app), Open::Pause(1), "it chooses a row instead");
        write_release(&mut app, Key::ArrowDown);
        press_key(&mut app, Key::ArrowUp);
        press_key(&mut app, back);
        assert_eq!(open(&app), Open::Nothing);
        updates(&mut app, 3);
        assert!(view(&app).tick > before.tick);
        assert_eq!(view(&app).walking, None, "nor is a key left held");
    }
}

#[test]
fn a_key_let_go_while_paused_no_longer_walks() {
    let mut app = app();
    until_your_turn(&mut app);
    write_key(&mut app, Key::ArrowRight);
    updates(&mut app, 2);
    assert_eq!(view(&app).walking, Some(Direction::East));
    press_key(&mut app, Key::Escape);
    write_release(&mut app, Key::ArrowRight);
    app.update();
    press_key(&mut app, Key::Escape);
    updates(&mut app, 2);
    assert_eq!(view(&app).walking, None);
}

#[test]
fn the_rows_go_back_to_the_title_and_quit() {
    let mut app = app();
    until_your_turn(&mut app);
    let map = view(&app).colony.plots;
    leave(&mut app);
    let there = (open(&app), menu(&app));
    assert_eq!(there, (Open::Nothing, Menu::Title(Entry::Continue)));
    title::mark(&mut app, Entry::Start);
    launch(&mut app);
    let terrain = |plots: &[Plot]| plots.iter().map(|plot| plot.terrain).collect::<Vec<_>>();
    assert_ne!(
        terrain(&view(&app).colony.plots),
        terrain(&map),
        "a new map"
    );

    // Up from the first row is the last.
    press_key(&mut app, Key::Escape);
    press_key(&mut app, Key::ArrowUp);
    press_key(&mut app, Key::Enter);
    assert_eq!(app.should_exit(), Some(AppExit::Success));
}

#[test]
fn ctrl_c_quits_over_the_box_too() {
    let mut app = app();
    press_key(&mut app, Key::Escape);
    hold_ctrl_c(&mut app);
    assert_eq!(app.should_exit(), Some(AppExit::Success));
}

#[test]
fn losing_focus_opens_the_box_in_a_game_and_not_before_one() {
    let mut app = title_app(Rules::standard(), Duration::ZERO, SMALLEST, 7);
    send_focus(&mut app, false);
    app.update();
    assert_eq!(open(&app), Open::Nothing);
    let mut app = self::app();
    send_focus(&mut app, false);
    app.update();
    assert_eq!(open(&app), Open::Pause(0));
}

#[test]
fn the_box_shows_its_rows_in_every_window() {
    let mut app = app();
    press_key(&mut app, Key::Escape);
    insta::assert_snapshot!(composed_frame(&app));
    let mut app = sized_app(Duration::ZERO, LARGE);
    press_key(&mut app, Key::Escape);
    let mut boxes = app.world_mut().query_filtered::<&PixelBlock, With<Boxed>>();
    let rows = &boxes.single(app.world()).unwrap().rows;
    assert!(contains(rows, "> Continue <", 'b', 'k'));
    for row in ["Manual", "Back to title", "Exit"] {
        assert!(contains(rows, row, 'd', 'k'), "{row}");
    }
}
