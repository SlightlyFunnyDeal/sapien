//! A campaign on screen: what is said of the worlds, and the tables that add them up.

use super::ending::{bottom_line, crowned};
use super::saves::{Drawer, game, play_with, run_with};
use super::summary::{shows, yellow};
use super::*;
use crate::game::letters;
use crate::sim::{Difficulty, Mode};

/// The rules for a campaign whose worlds are over after a round, and that after a moment.
fn short() -> Rules {
    let mut rules = Rules::standard().played(Difficulty::Standard, Mode::Campaign);
    rules.rounds = 1;
    (rules.market.declare_ticks, rules.market.auction_ticks) = (10, 20);
    (rules.turn.wait_ticks, rules.turn.ticks) = (1, 60);
    rules
}

fn campaign(size: TerminalSize) -> App {
    // Drawn at the size it is wanted in only once it is there, which is quicker.
    let mut app = ruled_app(short(), Duration::ZERO, SMALLEST, 7);
    app.insert_resource(size);
    app
}

/// Plays on, past everything there is to read, until `is_there`.
fn play_on(app: &mut App, is_there: impl Fn(&View) -> bool) {
    for _ in 0..12_000 {
        let view = view(app);
        if is_there(&view) {
            app.update();
            return;
        }
        assert_ne!(view.phase, Phase::Over, "it never came to that");
        if view.phase.left_to_read().is_some() {
            press_key(app, character(' '));
        } else {
            app.update();
        }
    }
    panic!("it never came to that");
}

fn is_table(view: &View) -> bool {
    matches!(view.phase, Phase::Standings { .. })
}

/// Whether the last table of a world is up that isn't the last one.
fn is_done(view: &View) -> bool {
    is_table(view) && view.journey.next.is_some()
}

/// Whether the table is up that adds up the worlds before this one.
fn is_between(view: &View) -> bool {
    is_table(view) && view.colony.round == 0 && !view.journey.done.is_empty()
}

fn has_title(app: &App, title: &str, factor: usize) -> bool {
    let title = letters::enlarged(&letters::rows(title), factor);
    let left = (144 * factor - title[0].len()) / 2;
    shows(app, &title, (left, factor), yellow())
}

/// The lines of the row at `rank` in the smallest window.
fn row(app: &App, rank: usize) -> Vec<String> {
    let frame = composed_frame(app);
    let lines: Vec<_> = frame.lines().collect();
    let first = 6 + 15 * rank / 2;
    let cut = |line: &&str| -> String { line.chars().skip(21).take(58).collect() };
    let lines = lines[first..first + 5].iter().map(cut);
    let words = lines.map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "));
    words.filter(|line| !line.contains('▀')).collect()
}

/// What the row of the trader at `rank` says of the worlds that are done.
fn sums(view: &View, rank: usize) -> Vec<String> {
    let seat = usize::from(view.leaders()[rank].0);
    let done = view.journey.done.iter();
    let line = |label: &str, credits: i32| format!("{label} {credits}");
    done.map(|it| line(&it.world.name().to_uppercase(), it.standings[seat]))
        .chain([line("TOTAL", view.journey.totals()[seat])])
        .collect()
}

#[test]
fn the_last_table_of_a_world_says_who_did_best_and_where_the_ship_goes() {
    let mut app = campaign(SMALLEST);
    play_on(&mut app, |view| matches!(view.phase, Phase::LandRush(_)));
    assert!(composed_frame(&app).contains("WORLD 1, ROUND 1 OF 1: LAND RUSH"));
    play_on(&mut app, is_done);
    assert!(has_title(&app, "AFTER TEMPERATE", 1));
    assert_eq!(row(&app, 0)[0].split(' ').next(), Some("MONEY"));
    let next = view(&app).journey.next.unwrap();
    let (line, name) = (bottom_line(&app), next.name());
    assert!(line.contains("did best here. Nothing of it comes along."));
    assert!(line.contains(name), "{name} in {line}");
    play_on(&mut app, |view| matches!(view.phase, Phase::Departure(_)));
    let line = bottom_line(&app);
    assert!(
        line.contains("The ship leaves for") && line.contains(name),
        "{line}"
    );
}

#[test]
fn the_traders_walk_out_to_a_table_that_adds_up_the_worlds() {
    let mut app = campaign(SMALLEST);
    for number in 1..=2 {
        play_on(&mut app, |view| {
            is_between(view) && view.journey.done.len() == number
        });
        let now = view(&app);
        assert!(has_title(&app, "CAMPAIGN", 1));
        let mut colonies = 0;
        for rank in 0..SEATS {
            let expected = sums(&now, rank);
            assert_eq!(expected.len(), number + 1);
            assert_eq!(row(&app, rank), expected, "{rank}");
            let seat = usize::from(now.leaders()[rank].0);
            assert_eq!(
                pixel(&app, 8, (15 * rank + 19) as u16),
                suit(seat),
                "{rank}"
            );
            colonies += now.journey.totals()[seat];
        }
        let total = letters::rows(&format!("COLONIES {colonies}"));
        assert!(shows(
            &app,
            &total,
            ((144 - total[0].len()) / 2, 73),
            yellow()
        ));
        let line = bottom_line(&app);
        assert!(line.contains(now.colony.world.name()), "{line}");
        play_on(&mut app, |view| matches!(view.phase, Phase::LandRush(_)));
        let phase = format!("WORLD {}, ROUND 1 OF 1: LAND RUSH", number + 1);
        assert!(composed_frame(&app).contains(&phase), "{phase}");
    }
}

#[test]
fn the_line_under_the_campaign_s_table_says_who_leads_and_by_how_much() {
    let mut app = campaign(SMALLEST);
    play_on(&mut app, is_between);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    for (standings, first, words) in [
        (
            [900, 542, 0, 30],
            0,
            "You are ahead by 358, which the others",
        ),
        (
            [200, 542, 543, 30],
            2,
            "Green is ahead by 1, which you have",
        ),
        ([200, 542, 40, 542], 1, "Nobody is ahead"),
    ] {
        app.world_mut().resource_mut::<Play>().stage(|view| {
            view.journey.done[0].standings = standings;
        });
        app.update();
        let line = bottom_line(&app);
        assert!(line.contains(words), "{line}");
        assert_eq!(line_colour(&app), suit(first));
    }
}

#[test]
fn whoever_leads_the_campaign_walks_to_the_first_place() {
    let mut app = campaign(SMALLEST);
    play_on(&mut app, is_done);
    play_on(
        &mut app,
        |view| matches!(&view.phase, Phase::Arrival(flight) if flight.left == 1),
    );
    let there = SeatId::ALL.map(|seat| pixel(&app, 8, 19 + 15 * u16::from(seat.0)));
    let leaders = view(&app).leaders().map(|seat| suit(seat.0.into()));
    assert_eq!(there, leaders);
    // By what they have on the new world they would stand in another order.
    assert_ne!(view(&app).leaders(), view(&app).colony.ranking());
}

#[test]
fn the_map_is_the_next_world_s_once_the_ship_comes_down() {
    let mut app = campaign(SMALLEST);
    let ground = |app: &App| {
        let palette = Art::standard();
        let world = view(app).colony.world;
        (world, palette.field(world).ground.into())
    };
    play_on(&mut app, is_done);
    let first = ground(&app);
    play_on(&mut app, |view| matches!(view.phase, Phase::Arrival(_)));
    let second = ground(&app);
    assert_ne!(first, second);
    updates(&mut app, 2);
    let frame = composed_buffer(&app);
    let has = |colour: Color| {
        frame
            .content
            .iter()
            .any(|cell| [cell.fg, cell.bg].contains(&colour))
    };
    assert!(has(second.1) && !has(first.1));
}

#[test]
fn the_final_standings_add_up_three_worlds_and_so_do_the_humans() {
    for size in [SMALLEST, LARGE] {
        let mut app = campaign(size);
        play_on(&mut app, |view| view.phase == Phase::Over);
        let now = view(&app);
        let factor = if size == LARGE { 2 } else { 1 };
        assert!(has_title(&app, "FINAL STANDINGS", factor));
        let first = now.leaders()[0];
        let total = now.journey.totals()[usize::from(first.0)].to_string();
        if size == LARGE {
            let rows = letters::spread("TOTAL", &total, 136);
            assert!(shows(&app, &rows, (40, 16 + 18), suit(first.0.into())));
        } else {
            assert_eq!(crowned(&app, 10), 6);
            for rank in 0..SEATS {
                assert_eq!(row(&app, rank), sums(&now, rank), "{rank}");
            }
            let line = bottom_line(&app);
            assert!(line.contains("The colonies"), "{line}");
        }
        press_key(&mut app, character(' '));
        let colonies: i32 = now.journey.totals().iter().sum();
        let words = format!("The colonies come to {colonies}.");
        assert!(says(&mut app, &words), "{}", composed_frame(&app));
        if size == SMALLEST {
            let humans = now.humans.unwrap();
            let frame = composed_frame(&app);
            assert!(frame.contains(&format!("{} GOT AWAY", humans.escaped)));
            assert!(frame.contains(&format!("{} GOODS TAKEN", humans.taken)));
        }
    }
}

#[test]
fn a_campaign_left_on_its_second_world_comes_back_with_the_rules_there() {
    let drawer = Drawer::default();
    let mut app = play_with(short(), &drawer);
    let first = game(&app).rules().clone();
    play_on(&mut app, |view| {
        view.journey.nth() == 2 && matches!(view.phase, Phase::LandRush(_))
    });
    let (left, rules) = (view(&app), game(&app).rules().clone());
    assert_ne!(rules, first, "every world but Temperate changes something");
    leave(&mut app);
    for mut app in [app, run_with(short(), &drawer, SMALLEST)] {
        let at = format!("{}, world 2 of 3, round 1 of 1.", left.colony.world.name());
        assert!(bottom_line(&app).contains(&at), "{}", bottom_line(&app));
        press_key(&mut app, character(' '));
        assert_eq!(view(&app), left);
        assert_eq!(game(&app).rules(), &rules);
    }
}
