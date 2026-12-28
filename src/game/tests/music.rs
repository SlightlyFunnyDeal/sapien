//! The music asked for through a round, an uprising and a pause.

use super::opening::{asked, heard_until};
use super::uprising::{is_report, rebellious, risen};
use super::*;
use crate::game::Tune;
use crate::sim::Mood;

#[test]
fn what_traders_do_has_a_tune_and_what_happens_to_them_has_none() {
    let mut app = app();
    leave_table(&mut app);
    asked(&mut app);
    let heard = heard_until(&mut app, |phase| matches!(phase, Phase::Standings { .. }));
    let turns = Some(Tune::Turns(Mood::Calm));
    let auctions = Some(Tune::Auction);
    assert_eq!(heard, [turns, None, auctions, Some(Tune::March)]);
}

#[test]
fn the_land_rush_and_a_land_sale_have_theirs() {
    let mut rules = Rules::standard();
    rules.market.sale.one_in = 1;
    let mut app = ruled_app(rules, Duration::ZERO, SMALLEST, 7);
    play_round(&mut app);
    asked(&mut app);
    press_key(&mut app, character(' '));
    let heard = heard_until(&mut app, |phase| matches!(phase, Phase::Turn(_)));
    let turns = Some(Tune::Turns(Mood::Calm));
    assert_eq!(heard, [Some(Tune::Rush), Some(Tune::Auction), turns]);
}

#[test]
fn the_turns_tune_goes_by_the_humans_mood() {
    for (start, mood) in [
        (3000, Mood::Uneasy),
        (6000, Mood::Angry),
        (9000, Mood::Furious),
    ] {
        let mut rules = Rules::standard();
        rules.unrest.start = start;
        rules.uprising.per_point = 0;
        let mut app = ruled_app(rules, Duration::ZERO, SMALLEST, 7);
        leave_table(&mut app);
        asked(&mut app);
        let heard = heard_until(&mut app, |phase| matches!(phase, Phase::Turn(_)));
        assert_eq!(heard, [Some(Tune::Turns(mood))], "{mood:?}");
    }
}

#[test]
fn a_hunt_has_a_chase_and_the_rest_of_an_uprising_nothing() {
    let mut app = risen(rebellious(), SMALLEST);
    assert_eq!(asked(&mut app).last(), Some(&None), "they leave");
    let heard = heard_until(&mut app, is_report);
    assert_eq!(heard, [Some(Tune::Hunt), None], "once for all four");
}

#[test]
fn the_same_tune_is_asked_for_again_after_a_pause() {
    let mut app = app();
    until_your_turn(&mut app);
    asked(&mut app);
    press_key(&mut app, Key::Escape);
    assert_eq!(asked(&mut app), [None]);
    press_key(&mut app, Key::Escape);
    assert_eq!(asked(&mut app), [Some(Tune::Turns(Mood::Calm))]);
}

#[test]
fn a_window_too_small_to_play_in_holds_the_tune() {
    let mut app = app();
    until_your_turn(&mut app);
    asked(&mut app);
    app.insert_resource(TerminalSize::new(100, 30));
    updates(&mut app, 2);
    assert_eq!(asked(&mut app), [None]);
    app.insert_resource(SMALLEST);
    updates(&mut app, 2);
    assert_eq!(asked(&mut app), [Some(Tune::Turns(Mood::Calm))]);
}
