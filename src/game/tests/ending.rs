//! The end of a game: the final standings, the verdict, and the next game.

use super::summary::{after_a_round, ranked, shows, yellow};
use super::*;
use crate::game::letters;

/// The rules for a game of one round, with these grades.
pub(super) fn one_round(grades: [i32; 3]) -> Rules {
    let mut rules = Rules::standard();
    rules.rounds = 1;
    rules.standings.grades = grades;
    rules
}

/// Plays a game to its end, with only its first key pressed.
pub(super) fn play_out(app: &mut App) {
    leave_table(app);
    run_until(app, |phase| *phase == Phase::Over);
    app.update();
}

pub(super) fn ended(grades: [i32; 3]) -> App {
    let mut app = ruled_app(one_round(grades), Duration::ZERO, SMALLEST, 7);
    play_out(&mut app);
    app
}

/// Goes on from the final standings, past the humans' moment.
pub(super) fn leave_standings(app: &mut App) {
    press_key(app, character(' '));
    press_key(app, character(' '));
    assert!(is_title(app));
}

/// The last line of the window.
pub(super) fn bottom_line(app: &App) -> String {
    composed_frame(app).lines().last().unwrap().to_owned()
}

#[test]
fn a_game_ends_on_its_final_standings() {
    let app = ended([0; 3]);
    let frame = composed_frame(&app);
    assert!(frame.contains("GAME OVER") && !frame.contains("Space"));
    let title = letters::rows("FINAL STANDINGS");
    let left = (144 - title[0].len()) / 2;
    assert!(shows(&app, &title, (left, 1), yellow()));
    let standings = view(&app).colony.holdings.map(|it| it.standing);
    let place = |seat: usize| frame.find(&standings[seat].to_string()).unwrap();
    let highest = (0..4).max_by_key(|seat| standings[*seat]).unwrap();
    assert!((0..4).all(|seat| place(highest) <= place(seat)), "{frame}");
    let winner = ["You win.", "Blue wins.", "Green wins.", "Purple wins."];
    assert!(bottom_line(&app).contains(winner[highest]), "{frame}");
    assert_eq!(line_colour(&app), suit(highest));
    insta::assert_snapshot!(frame);
}

#[test]
fn only_the_final_standings_have_the_humans_by_their_name_on_paper() {
    let between = composed_frame(&after_a_round(SMALLEST));
    assert_eq!(between.matches("HUMANS ").count(), 4, "{between}");
    let last = composed_frame(&ended([0; 3]));
    assert_eq!(last.matches("S.A.P.I.E.N. ").count(), 4, "{last}");
    assert!(!last.contains("HUMANS") && !between.contains("S.A.P"));

    let mut app = ruled_app(one_round([0; 3]), Duration::ZERO, LARGE, 7);
    play_out(&mut app);
    let (first, worth) = ranked(&app)[0];
    let row = letters::spread("S.A.P.I.E.N.", &worth.humans.to_string(), 136);
    let at = (40, 16 + 6 * 3);
    assert!(shows(&app, &row, at, suit(first.0.into())));
}

/// How much of a crown shows over the row that starts at `top` in the smallest
/// window, where a cat's ears are and above them.
pub(super) fn crowned(app: &App, top: u16) -> usize {
    let gold = Art::standard().summary.crown[0].1.into();
    let above = |x| (top - 1..=top).filter(move |y| pixel(app, x, *y) == gold);
    (6..11).flat_map(above).count()
}

#[test]
fn only_the_winner_of_a_game_wears_a_crown() {
    assert_eq!(crowned(&after_a_round(SMALLEST), 10), 0);
    let app = ended([0; 3]);
    assert_eq!([10, 25, 40, 55].map(|top| crowned(&app, top)), [6, 0, 0, 0]);
}

#[test]
fn the_verdict_goes_by_what_the_colony_comes_to() {
    const NEVER: i32 = i32::MAX;
    let grades = [
        ([NEVER; 3], "ruined"),
        ([1, NEVER, NEVER], "got by"),
        ([1, 1, NEVER], "did well"),
        ([1; 3], "rich"),
    ];
    for (grades, word) in grades {
        let line = bottom_line(&ended(grades));
        assert!(
            line.contains(&format!("The colony {word}"))
                || line.contains(&format!("The colony is {word}")),
            "{line}"
        );
    }
    let rules = one_round([10, 20, 30]).standings;
    assert_eq!(
        [9, 10, 29, 30].map(|colony| rules.grade(colony)),
        [0, 1, 2, 3]
    );
}

#[test]
fn space_goes_back_to_the_title_and_the_next_game_hears_no_key_of_the_last() {
    for delay in [0, 150] {
        let rules = one_round([0; 3]);
        let delay = Duration::from_millis(delay);
        let mut app = ruled_app(rules, delay, SMALLEST, 7);
        reports_releases(&mut app, true);
        let first = view(&app).colony.plots;
        play_out(&mut app);
        write_key(&mut app, Key::ArrowLeft);
        updates(&mut app, 5);
        for _ in ["the humans", "the title"] {
            write_key(&mut app, character(' '));
            updates(&mut app, 1);
            write_release(&mut app, character(' '));
            updates(&mut app, 10);
        }
        assert!(is_title(&app));
        launch(&mut app);
        let next = view(&app);
        assert!(matches!(next.phase, Phase::Arrival(_)), "{:?}", next.phase);
        assert_eq!(next.colony.round, 0);
        assert_ne!(next.colony.plots, first, "another map");
        updates(&mut app, 5);
        assert_eq!(view(&app).walking, None, "the key held at the end");
        write_release(&mut app, Key::ArrowLeft);
        land(&mut app);
        leave_table(&mut app);
        updates(&mut app, 5);
        assert!(matches!(view(&app).phase, Phase::LandRush(_)));
        assert_eq!(view(&app).walking, None);
        assert!(
            composed_frame(&app).contains("Move your box"),
            "no old news"
        );
    }
}

#[test]
fn the_same_seed_gives_the_same_games() {
    let second_map = || {
        let mut app = ended([0; 3]);
        leave_standings(&mut app);
        view(&app).colony.plots
    };
    assert_eq!(second_map(), second_map());
}

#[test]
fn a_press_moves_a_box_in_the_next_game_without_key_releases() {
    let mut app = ended([0; 3]);
    reports_releases(&mut app, false);
    let left = |app: &mut App| {
        leave_table(app);
        press_key(app, Key::ArrowLeft);
        updates(app, 2);
        match view(app).phase {
            Phase::LandRush(rush) => rush.cursors[0],
            other => panic!("{other:?}"),
        }
    };
    leave_standings(&mut app);
    launch(&mut app);
    land(&mut app);
    assert_eq!(left(&mut app), PlotId::at(3, 2));
    run_until(&mut app, |phase| *phase == Phase::Over);
    leave_standings(&mut app);
    launch(&mut app);
    land(&mut app);
    assert_eq!(
        left(&mut app),
        PlotId::at(3, 2),
        "the last press is long ago"
    );
}

/// The colours of the sprites that carry component `C`.
fn palettes<C: bevy_ecs::component::Component>(app: &mut App) -> Vec<Color> {
    let mut sprites = app
        .world_mut()
        .query_filtered::<&plurimus::sprite::PixelBlock, bevy_ecs::query::With<C>>();
    let world = app.world();
    let palettes = sprites
        .iter(world)
        .flat_map(|sprite| sprite.palette.clone());
    palettes.map(|(_, colour)| colour).collect()
}

#[test]
fn a_new_game_in_another_suit_shows_your_cat_in_it() {
    let mut app = ended([0; 3]);
    let blue = suit(1);
    leave_standings(&mut app);
    press_key(&mut app, character(' '));
    press_key(&mut app, Key::ArrowRight);
    press_key(&mut app, character(' '));
    press_key(&mut app, character(' '));
    land(&mut app);
    until_your_turn(&mut app);
    app.update();
    assert!(palettes::<crate::game::walkers::Cat>(&mut app).contains(&blue));
}
