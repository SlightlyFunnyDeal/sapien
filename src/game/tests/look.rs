//! Looking round the map while a rival takes a turn, or while the game waits.

use super::*;
use crate::game::layout::{COLONY, PORT as INSIDE, WorldCamera};
use crate::game::look::Look;
use crate::game::menu::Entry;
use crate::game::title::NAME;
use bevy_ecs::prelude::With;
use plurimus::bevy_camera::visibility::RenderLayers;

/// An app in a rival's turn, with the rival in the base.
fn watching(size: TerminalSize) -> App {
    let mut app = sized_app(Duration::ZERO, size);
    until_a_rivals_turn(&mut app);
    app
}

fn looked(app: &App) -> Option<PlotId> {
    app.world().resource::<Look>().plot()
}

pub fn shows(app: &mut App, layer: &RenderLayers) -> bool {
    let mut cameras = app
        .world_mut()
        .query_filtered::<&RenderLayers, With<WorldCamera>>();
    cameras.single(app.world()).unwrap().intersects(layer)
}

#[test]
fn an_arrow_brings_up_the_map_and_the_next_ones_move_the_box() {
    let mut app = watching(SMALLEST);
    assert!(shows(&mut app, &INSIDE) && composed_frame(&app).contains(NAME));
    press_key(&mut app, Key::ArrowUp);
    assert_eq!(looked(&app), Some(PlotId::at(4, 2)), "first on the base");
    assert!(shows(&mut app, &COLONY) && !shows(&mut app, &INSIDE));
    app.update();
    assert!(!composed_frame(&app).contains(NAME), "no room's name");
    assert!(says(&mut app, "The colony base."));
    assert_eq!(pixel(&app, 4 * 16, 2 * 16), suit(0));
    press_key(&mut app, Key::ArrowUp);
    press_key(&mut app, character('d'));
    assert_eq!(looked(&app), Some(PlotId::at(5, 1)));
    for _ in 0..4 {
        updates(&mut app, 3);
        press_key(&mut app, Key::ArrowUp);
    }
    assert_eq!(looked(&app), Some(PlotId::at(5, 0)), "it stops at the edge");
}

#[test]
fn the_rules_never_hear_of_it() {
    let (mut idle, mut busy) = (watching(SMALLEST), watching(SMALLEST));
    for key in [Key::ArrowUp, Key::ArrowRight, character(' '), Key::ArrowUp] {
        press_key(&mut busy, key);
        updates(&mut idle, 2);
        assert_eq!(view(&busy), view(&idle));
    }
    assert!(looked(&busy).is_some());
}

#[test]
fn one_can_look_round_once_an_event_or_a_harvest_has_been_shown() {
    let mut app = app();
    leave_table(&mut app);
    let pauses: [fn(&Phase) -> bool; 2] = [
        |phase| matches!(phase, Phase::Happening { .. }),
        |phase| matches!(phase, Phase::Production(_)),
    ];
    for is_on in pauses {
        run_until(&mut app, is_on);
        press_key(&mut app, Key::ArrowUp);
        assert_eq!(looked(&app), None, "there is something to watch");
        run_until(&mut app, |phase| is_on(phase) && phase.is_pause());
        press_key(&mut app, Key::ArrowUp);
        press_key(&mut app, Key::ArrowUp);
        assert!(looked(&app).is_some());
        press_key(&mut app, character(' '));
        assert!(looked(&app).is_none() && view(&app).phase.is_pause());
        press_key(&mut app, Key::ArrowUp);
        assert!(looked(&app).is_some());
        press_key(&mut app, character(' '));
        press_key(&mut app, character(' '));
        assert!(!is_on(&view(&app).phase));
    }
}

#[test]
fn another_game_starts_on_the_base_again() {
    let mut app = watching(SMALLEST);
    press_key(&mut app, Key::ArrowLeft);
    updates(&mut app, 3);
    press_key(&mut app, Key::ArrowLeft);
    assert_eq!(looked(&app), Some(PlotId::at(3, 2)));
    leave(&mut app);
    title::mark(&mut app, Entry::Start);
    launch(&mut app);
    land(&mut app);
    until_a_rivals_turn(&mut app);
    press_key(&mut app, Key::ArrowLeft);
    assert_eq!(looked(&app), Some(PlotId::at(4, 2)));
}

#[test]
fn space_or_five_seconds_without_a_key_goes_back_to_watching() {
    let mut app = watching(SMALLEST);
    press_key(&mut app, Key::ArrowLeft);
    updates(&mut app, 4);
    press_key(&mut app, Key::ArrowLeft);
    let left = Some(PlotId::at(3, 2));
    assert_eq!(looked(&app), left);
    updates(&mut app, 97);
    assert_eq!(looked(&app), left, "just under five seconds");
    assert!(!shows(&mut app, &INSIDE));
    updates(&mut app, 3);
    assert_eq!(looked(&app), None);
    press_key(&mut app, Key::ArrowLeft);
    assert_eq!(looked(&app), left, "it is where it was left");
    press_key(&mut app, character(' '));
    assert_eq!(looked(&app), None);
}

#[test]
fn a_held_key_moves_the_box_every_150_ms_and_does_not_bring_up_the_map() {
    let mut app = watching(SMALLEST);
    write_repeat(&mut app, Key::ArrowLeft);
    updates(&mut app, 2);
    assert_eq!(looked(&app), None);
    updates(&mut app, 3);
    write_key(&mut app, Key::ArrowLeft);
    updates(&mut app, 5);
    for _ in 0..6 {
        write_repeat(&mut app, Key::ArrowLeft);
        app.update();
    }
    assert_eq!(looked(&app), Some(PlotId::at(2, 2)));
}

#[test]
fn two_quick_taps_move_the_box_twice_and_without_releases_once() {
    for (reports, column) in [(true, 2), (false, 3)] {
        let mut app = watching(SMALLEST);
        press_key(&mut app, Key::ArrowLeft);
        updates(&mut app, 4);
        reports_releases(&mut app, reports);
        write_key(&mut app, Key::ArrowLeft);
        write_repeat(&mut app, Key::ArrowLeft);
        app.update();
        assert_eq!(looked(&app), Some(PlotId::at(column, 2)), "{reports}");
    }
}

#[test]
fn it_waits_while_paused_and_ends_with_the_rivals_turns() {
    let mut app = watching(SMALLEST);
    press_key(&mut app, Key::ArrowLeft);
    press_key(&mut app, Key::Escape);
    updates(&mut app, 150);
    press_key(&mut app, Key::Escape);
    assert!(looked(&app).is_some());
    while matches!(view(&app).phase, Phase::Turn(turn) if turn.seat != SEAT) {
        press_key(&mut app, Key::ArrowLeft);
    }
    assert_eq!(looked(&app), None);
}
