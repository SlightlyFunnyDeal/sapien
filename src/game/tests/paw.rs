//! The paw that blinks in the corner while the game waits for this player.

use super::*;
use crate::game::art::PAW;

/// Whether the paw is in the corner, whole and in the player's colour.
fn is_there(app: &App) -> bool {
    let layout = screen(app);
    let one = layout.sprites().factor();
    let paw = layout.sprites().rows(PAW);
    let paw: Vec<String> = paw.iter().map(|row| row.replace('a', "#")).collect();
    let (wide, tall) = sprite::size(&paw);
    let (width, height) = layout.pixels();
    // The clock's bar is two wide, and the paw's edge and the gap round it one each.
    let left = width - 4 * one - wide;
    let top = height - 2 * one - tall;
    summary::shows(app, &paw, (left, top), suit(0))
}

/// In how many frames of 1.2 seconds it is there.
fn blinks(app: &mut App) -> usize {
    let is_on = |_: &usize| {
        app.update();
        is_there(app)
    };
    (0..24).filter(is_on).count()
}

#[test]
fn it_blinks_once_an_event_or_a_harvest_has_been_shown_and_on_the_summary() {
    let is_event = |phase: &Phase| matches!(phase, Phase::Happening { .. });
    let is_harvest = |phase: &Phase| matches!(phase, Phase::Production(_));
    for size in [SMALLEST, LARGE] {
        let mut app = sized_app(Duration::ZERO, size);
        assert_eq!(blinks(&mut app), 12, "before the first round");
        leave_table(&mut app);
        let pauses: [&dyn Fn(&Phase) -> bool; 2] = [&is_event, &is_harvest];
        for is_on in pauses {
            run_until(&mut app, is_on);
            while !view(&app).phase.is_pause() {
                assert!(!is_there(&app), "there is something to watch");
                app.update();
            }
            assert_eq!(blinks(&mut app), 12, "{size:?}");
        }
        press_key(&mut app, character(' '));
        assert_eq!(blinks(&mut app), 0, "the auction goes on without anybody");
    }
}

#[test]
fn it_blinks_on_a_report_and_once_the_humans_stand_among_the_traders() {
    let mut app = uprising::risen(reveal::rules(0), SMALLEST);
    assert_eq!(blinks(&mut app), 0);
    run_until(&mut app, uprising::is_report);
    assert_eq!(blinks(&mut app), 12);
    press_key(&mut app, character(' '));
    run_until(&mut app, |phase| *phase == Phase::Over);
    assert_eq!(blinks(&mut app), 0, "the humans are still to come");
    press_key(&mut app, character(' '));
    assert_eq!(blinks(&mut app), 12);
}

#[test]
fn it_goes_for_who_has_gone_on_or_has_a_bot_in_their_seat_or_something_open() {
    let mut app = app();
    while !is_there(&app) {
        app.update();
    }
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    let waits = |app: &mut App, ready: bool, person: bool| {
        app.world_mut().resource_mut::<Play>().stage(|view| {
            view.people = [person, true, false, false];
            view.ready = [ready, false, false, false];
        });
        app.update();
        is_there(app)
    };
    assert!(waits(&mut app, false, true));
    assert!(!waits(&mut app, true, true));
    assert!(!waits(&mut app, false, false));
    assert!(waits(&mut app, false, true));
    for key in [character('?'), Key::Escape] {
        press_key(&mut app, key);
        assert!(open(&app).is_open() && !is_there(&app));
        press_key(&mut app, Key::Escape);
        assert!(is_there(&app));
    }
}
