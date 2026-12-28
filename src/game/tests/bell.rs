//! The bell that calls somebody back from another window.

use super::online::{at_table, goes_on, hall, ruled};
use super::uprising::rebellious;
use super::*;
use crate::game::Bell;
use crate::host::Far;
use crate::host::hall::Hall;
use crate::sim::Lot;
use bevy_ecs::prelude::{MessageReader, ResMut, Resource};
use plurimus::bevy_input::keyboard::KeyboardFocusLost;

/// How often it rang.
#[derive(Resource, Default)]
struct Rang(usize);

fn count(mut bells: MessageReader<Bell>, mut rang: ResMut<Rang>) {
    rang.0 += bells.read().count();
}

fn rang(app: &App) -> usize {
    app.world().resource::<Rang>().0
}

fn hears(app: &mut App) {
    app.init_resource::<Rang>();
    app.add_systems(bevy_app::Last, count);
}

fn look_away(app: &mut App) {
    app.world_mut().write_message(KeyboardFocusLost);
    app.update();
}

/// A game with a friend, that has just begun.
fn table() -> (Hall, App, Far) {
    table_in(hall())
}

fn table_in(hall: Hall) -> (Hall, App, Far) {
    let (mut app, far) = at_table(&hall, SMALLEST, "");
    hears(&mut app);
    (hall, app, far)
}

/// Lets the game go on until this is on, and returns how often it rang meanwhile.
fn until((hall, app, far): &mut (Hall, App, Far), on: impl Fn(&App) -> bool) -> usize {
    let before = rang(app);
    for _ in 0..20_000 {
        if on(app) {
            return rang(app) - before;
        }
        let last = rang(app);
        app.update();
        goes_on(app, hall, far);
        let phase = view(app).phase;
        let is_everyones = matches!(phase, Phase::LandRush(_) | Phase::Auction(_));
        assert!(
            rang(app) == last || is_everyones || acts(app, SEAT),
            "{phase:?}"
        );
    }
    panic!("it never comes: {:?}", view(app).phase);
}

fn acts(app: &App, seat: SeatId) -> bool {
    view(app).phase.acting() == Some(seat)
}

#[test]
fn it_rings_once_as_each_phase_begins_in_which_they_can_act() {
    let mut table = table();
    look_away(&mut table.1);
    let is_rush = |app: &App| matches!(view(app).phase, Phase::LandRush(_));
    let is_auction = |app: &App| matches!(view(app).phase, Phase::Auction(_));
    assert_eq!(until(&mut table, is_rush), 1);
    assert_eq!(until(&mut table, |app| acts(app, SEAT)), 1);
    let is_next = |app: &App| !acts(app, SEAT);
    assert_eq!(until(&mut table, is_next), 0);
    assert_eq!(until(&mut table, is_auction), 1);
    // One good after the other is no reason to ring again.
    assert_eq!(until(&mut table, |app| !is_auction(app)), 0);
}

#[test]
fn it_rings_for_a_land_sale_and_their_own_hunt() {
    let mut rules = rebellious();
    (rules.market.sale.one_in, rules.market.sale.first_round) = (1, 1);
    let mut table = table_in(ruled(rules));
    until(&mut table, |app| {
        matches!(view(app).phase, Phase::LandRush(_))
    });
    look_away(&mut table.1);
    let is_sale =
        |app: &App| matches!(view(app).phase, Phase::Auction(it) if matches!(it.lot, Lot::Plot(_)));
    assert_eq!(until(&mut table, is_sale), 1);
    let is_uprising = |app: &App| matches!(view(app).phase, Phase::Uprising(_));
    until(&mut table, is_uprising);
    // By now a bot has their chair, which they take back.
    press_key(&mut table.1, Key::ArrowRight);
    until(&mut table, |app| view(app).people[0]);
    look_away(&mut table.1);
    assert_eq!(until(&mut table, |app| acts(app, SEAT)), 1);
    assert!(is_uprising(&table.1), "a hunt");
}

#[test]
fn it_does_not_ring_in_front_of_them_nor_without_sound() {
    let mut table = table();
    look_away(&mut table.1);
    // The first key says that they are back.
    press_key(&mut table.1, Key::ArrowRight);
    let is_rush = |app: &App| matches!(view(app).phase, Phase::LandRush(_));
    assert_eq!(until(&mut table, is_rush), 0);
    press_key(&mut table.1, character('m'));
    press_key(&mut table.1, character('m'));
    assert_eq!(sound(&table.1), Sound::Off);
    look_away(&mut table.1);
    assert_eq!(until(&mut table, |app| acts(app, SEAT)), 0);
}

#[test]
fn it_does_not_ring_for_a_turn_that_a_bot_has() {
    let mut table = table();
    look_away(&mut table.1);
    for _ in ["one", "two"] {
        assert!(until(&mut table, |app| acts(app, SEAT)) > 0);
        until(&mut table, |app| !acts(app, SEAT));
    }
    until(&mut table, |app| !view(app).people[0]);
    assert_eq!(until(&mut table, |app| acts(app, SEAT)), 0);
}

#[test]
fn a_game_that_waits_for_them_never_rings() {
    let mut app = sized_app(Duration::ZERO, SMALLEST);
    hears(&mut app);
    look_away(&mut app);
    assert!(matches!(open(&app), Open::Pause(_)));
    press_key(&mut app, Key::Escape);
    look_away(&mut app);
    press_key(&mut app, Key::Escape);
    until_your_turn(&mut app);
    assert_eq!(rang(&app), 0);
}
