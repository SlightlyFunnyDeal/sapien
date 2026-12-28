//! The opening on screen: the ship landing, the traders walking out, and the
//! ship leaving.

use bevy_ecs::message::Messages;

use super::*;
use crate::game::{Music, Tune};

/// A game of the standard rules on its way down, in the smallest window.
fn arriving() -> App {
    landing_app(Rules::standard(), Duration::ZERO, SMALLEST, 7)
}

/// Whether any pixel of the world view is `colour`.
fn shows(app: &App, colour: Color) -> bool {
    (0..80).any(|y| (0..144).any(|x| pixel(app, x, y) == colour))
}

#[test]
fn the_ship_lands_then_the_traders_walk_out_to_the_table() {
    let mut app = arriving();
    assert!(composed_frame(&app).contains("Landing on Temperate."));
    updates(&mut app, 40);
    assert!(shows(&app, hull()), "the ship is over the map");
    let flight = Rules::standard().opening.flight_ticks;
    while view(&app).tick < u64::from(flight) + 20 {
        app.update();
    }
    assert!(!shows(&app, hull()), "it is down");
    let brow = |app: &App| pixel(app, 8, 12);
    let theirs = first_brow(&app);
    assert_ne!(brow(&app), theirs, "nobody is at the table yet");
    run_until(
        &mut app,
        |phase| matches!(phase, Phase::Arrival(flight) if flight.left == 1),
    );
    assert_eq!(brow(&app), theirs, "the first is in their place");
    run_until(&mut app, |phase| matches!(phase, Phase::Standings { .. }));
    assert_eq!(brow(&app), theirs, "where the table has them");
}

#[test]
fn space_skips_the_landing_and_the_lift_off() {
    let mut app = arriving();
    press_key(&mut app, character(' '));
    updates(&mut app, 2);
    assert!(matches!(view(&app).phase, Phase::Standings { .. }));
    press_key(&mut app, character(' '));
    updates(&mut app, 20);
    assert!(matches!(view(&app).phase, Phase::Departure(_)));
    assert!(shows(&app, hull()), "the ship rises");
    assert!(composed_frame(&app).contains("The ship returns in nine rounds."));
    press_key(&mut app, character(' '));
    updates(&mut app, 2);
    assert!(matches!(view(&app).phase, Phase::LandRush(_)));
    assert!(!shows(&app, hull()));
}

#[test]
fn the_title_fills_in_and_a_suit_and_a_race_are_chosen() {
    let mut app = title_app(Rules::standard(), Duration::ZERO, SMALLEST, 7);
    let art = Art::standard();
    assert!(is_title(&app));
    assert!(
        !composed_frame(&app).contains("START"),
        "not before the title"
    );
    updates(&mut app, 50);
    let name = letters::enlarged(&letters::rows("S.A.P.I.E.N."), 2);
    let left = (144 - name[0].len()) / 2;
    assert!(summary::shows(
        &app,
        &name,
        (left, 11),
        art.menu.title.into()
    ));
    let menu = 2 * (crate::game::title::under_parade(&screen(&app)) - 1);
    let sky = [art.menu.space.into(), art.menu.stars.into()];
    for y in crate::game::parade::FEET as u16 + 1..menu {
        let is_clear = (0..144).all(|x| sky.contains(&pixel(&app, x, y)));
        assert!(is_clear, "nothing under the parade, at {y}");
    }
    assert!(composed_frame(&app).contains("> START <"));
    assert_eq!(view(&app).tick, 0, "the game waits");

    reports_releases(&mut app, false);
    press_key(&mut app, character(' '));
    assert!(composed_frame(&app).contains("CHOOSE YOUR SUIT"));
    assert!(composed_frame(&app).contains("Walking is less exact here."));
    reports_releases(&mut app, true);
    press_key(&mut app, Key::ArrowRight);
    assert!(composed_frame(&app).contains("Your suit is your colour"));
    press_key(&mut app, character(' '));
    press_key(&mut app, Key::ArrowRight);
    assert!(composed_frame(&app).contains("Siamese. They never stop talking."));
    let blue = art.suits[1].colour.into();
    assert_eq!(line_colour(&app), blue);
    press_key(&mut app, character(' '));
    let cat = view(&app).colony.cats[0];
    assert_eq!(
        (cat.race, cat.suit),
        (crate::sim::Race::Siamese, crate::sim::Suit::Blue)
    );
    assert!(matches!(view(&app).phase, Phase::Arrival(_)));
    updates(&mut app, 3);
    assert!(
        view(&app).tick > 0,
        "the Space that chose is not the one that skips"
    );
    assert!(matches!(view(&app).phase, Phase::Arrival(_)));
}

/// The music asked for since this was last asked.
pub(super) fn asked(app: &mut App) -> Vec<Option<Tune>> {
    let mut music = app.world_mut().resource_mut::<Messages<Music>>();
    music.drain().map(|Music(tune)| tune).collect()
}

/// The music asked for, frame by frame, until a phase `ends` it.
pub(super) fn heard_until(app: &mut App, ends: impl Fn(&Phase) -> bool) -> Vec<Option<Tune>> {
    let mut heard = asked(app);
    for _ in 0..20_000 {
        if ends(&view(app).phase) {
            return heard;
        }
        play_frame(app);
        heard.extend(asked(app));
    }
    panic!("it never came: {heard:?}");
}

#[test]
fn the_theme_plays_before_a_game_then_the_engine_and_the_march_to_the_table() {
    let mut app = title_app(Rules::standard(), Duration::ZERO, SMALLEST, 7);
    assert_eq!(asked(&mut app), [Some(Tune::Theme)]);
    updates(&mut app, 5);
    assert_eq!(asked(&mut app), [], "only when it changes");
    press_key(&mut app, character('m'));
    assert_eq!(asked(&mut app), [None], "the theme is music");
    press_key(&mut app, character('m'));
    press_key(&mut app, character('m'));
    assert_eq!(asked(&mut app), [Some(Tune::Theme)]);
    launch(&mut app);
    assert_eq!(asked(&mut app), [Some(Tune::Engine)]);
    let heard = heard_until(&mut app, |phase| matches!(phase, Phase::Standings { .. }));
    assert_eq!(heard, [Some(Tune::March)], "on into the table");
    press_key(&mut app, character('m'));
    assert_eq!(asked(&mut app), [None], "no music");
    press_key(&mut app, character('m'));
    leave_table(&mut app);
    assert_eq!(asked(&mut app), [], "no sound either");
    let mut app = landing_app(Rules::standard(), Duration::ZERO, SMALLEST, 7);
    asked(&mut app);
    press_key(&mut app, Key::Escape);
    assert_eq!(asked(&mut app), [None], "paused");
    press_key(&mut app, Key::Escape);
    asked(&mut app);
    land(&mut app);
    press_key(&mut app, character(' '));
    assert_eq!(
        asked(&mut app).last(),
        Some(&Some(Tune::Engine)),
        "the lift-off"
    );
    press_key(&mut app, character('m'));
    assert_eq!(asked(&mut app), [], "nobody calls it music");
    press_key(&mut app, character('m'));
    assert_eq!(asked(&mut app), [None]);
}
