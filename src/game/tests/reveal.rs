//! The humans' row on the final standings: when it comes, where it stands and
//! what is said of it.

use std::sync::LazyLock;

use super::cue::count;
use super::ending::{bottom_line, crowned, ended};
use super::summary::{ranked, shows};
use super::uprising::{is_report, risen};
use super::*;
use crate::game::Effect;
use crate::game::letters::{self, wrapped};
use crate::game::summary::verdict;
use crate::sim::{Crowd, Worth};

/// Where the rows start and how far apart they are, a trader's and the
/// humans'.
const LARGE_ROWS: (usize, usize, usize) = (16, 31, 19);

/// Rules for two rounds, the second with an uprising of everyone, where each who
/// gets away counts for this much.
pub(super) fn rules(escapee: u16) -> Rules {
    let mut rules = Rules::standard();
    (rules.uprising.from, rules.uprising.share) = (-5000, 100);
    (rules.market.declare_ticks, rules.market.auction_ticks) = (10, 20);
    (rules.rounds, rules.standings.escapee) = (2, escapee);
    rules
}

/// A game just over, in which nobody hunted for you.
pub(super) fn over(rules: Rules, size: TerminalSize) -> App {
    let mut app = risen(rules, size);
    run_until(&mut app, is_report);
    press_key(&mut app, character(' '));
    run_until(&mut app, |phase| *phase == Phase::Over);
    app.update();
    app
}

/// The same with the humans in their place.
fn revealed(escapee: u16, size: TerminalSize) -> App {
    // Drawn at the size it is wanted in only once it is over, which is quicker.
    let mut app = over(rules(escapee), SMALLEST);
    app.insert_resource(size);
    press_key(&mut app, character(' '));
    app
}

/// What the humans got away with, and what it comes to.
fn humans(app: &App) -> (Crowd, Worth) {
    let crowd = view(app).humans.expect("the game is over");
    (crowd, crowd.worth)
}

/// What an escapee has to count for to put the humans at each place.
pub(super) static PLACES: LazyLock<[u16; 5]> = LazyLock::new(|| {
    let app = over(rules(0), SMALLEST);
    let (crowd, worth) = humans(&app);
    let totals: Vec<_> = ranked(&app).iter().map(|(_, it)| it.total()).collect();
    let between = |above: i32, below: i32| {
        let each = (i32::midpoint(above, below) - worth.goods) / i32::from(crowd.escaped);
        u16::try_from(each).unwrap()
    };
    [
        between(2 * totals[0], totals[0]),
        between(totals[0], totals[1]),
        between(totals[1], totals[2]),
        between(totals[2], totals[3]),
        0,
    ]
});

/// The rows of the humans' three lines in letters, as wide as the large ones.
fn in_letters(crowd: Crowd, worth: Worth) -> Vec<Vec<String>> {
    let taken = crowd.taken;
    let lines = [
        (format!("{} GOT AWAY", crowd.escaped), worth.humans),
        (format!("{taken} GOODS TAKEN"), worth.goods),
        ("TOTAL".into(), worth.total()),
    ];
    let spread =
        |(label, credits): (String, i32)| letters::spread(&label, &credits.to_string(), 136);
    lines.map(spread).to_vec()
}

fn grey() -> Color {
    Art::standard().human.overalls.into()
}

#[test]
fn the_humans_show_up_after_three_seconds_and_with_a_sound() {
    let mut app = over(rules(100), SMALLEST);
    let before = composed_frame(&app);
    assert!(!before.contains("GOT AWAY"), "{before}");
    assert!(bottom_line(&app).contains("The colony is ruined."));
    // The clock stands still while something lies over the game.
    press_key(&mut app, Key::Escape);
    updates(&mut app, 100);
    press_key(&mut app, Key::Escape);
    updates(&mut app, 40);
    assert!(!composed_frame(&app).contains("GOT AWAY"));
    assert_eq!(count(&app, Effect::Reveal), 0);
    updates(&mut app, 20);
    let after = composed_frame(&app);
    assert!(after.contains("GOT AWAY"), "{after}");
    let colony: i32 = ranked(&app).iter().map(|(_, it)| it.total()).sum();
    let said = format!("The colony comes to {colony}. The humans have kept score too.");
    assert!(bottom_line(&app).contains(&said), "{after}");
    updates(&mut app, 100);
    assert_eq!(count(&app, Effect::Reveal), 1);
    press_key(&mut app, character(' '));
    assert!(is_title(&app));
}

#[test]
fn space_shows_the_humans_first_and_then_leaves() {
    let mut app = over(rules(100), SMALLEST);
    press_key(&mut app, character(' '));
    assert!(!is_title(&app) && composed_frame(&app).contains("GOT AWAY"));
    app.update();
    assert_eq!(count(&app, Effect::Reveal), 1);
    press_key(&mut app, character(' '));
    assert!(is_title(&app));
}

/// Checks a large window with the humans at `place`, line by line.
fn check_large(app: &App, place: usize) {
    let (_, line) = verdict(app.world().resource::<Play>());
    assert!(wrapped(&line, 288).len() <= 2, "{line}");
    let (first, trader, humans_row) = LARGE_ROWS;
    let (crowd, worth) = humans(app);
    let top = first + trader * place;
    for (line, rows) in in_letters(crowd, worth).iter().enumerate() {
        let is_there = shows(app, rows, (40, top + 6 * line), grey());
        assert!(is_there, "line {line} at place {place}");
    }
    for (rank, (seat, worth)) in ranked(app).into_iter().enumerate() {
        let below = if rank < place { 0 } else { humans_row };
        let rows = letters::spread("TOTAL", &worth.total().to_string(), 136);
        let at = (40, first + trader * rank + below + 24);
        assert!(shows(app, &rows, at, suit(seat.0.into())), "{place} {rank}");
        assert!(at.1 + letters::HEIGHT <= 160, "inside the view");
    }
    let boots = Art::standard().boots.into();
    let soles = (top + 17) as u16;
    assert!(place == 0 || (8..22).any(|x| pixel(app, x, soles) == boots));
    let is_red = |(x, y)| pixel(app, x, y) == Art::standard().human.lens.into();
    let head = if place == 0 { top } else { top - 8 } as u16;
    let mut face = (8..22).flat_map(|x| (head..head + 12).map(move |y| (x, y)));
    assert!(face.any(is_red), "The Vet has been at them");
}

/// Checks the smallest window with the humans at `place`: every total in order.
fn check_small(app: &App, place: usize) {
    let (crowd, worth) = humans(app);
    let frame = composed_frame(app);
    let mut totals: Vec<_> = ranked(app).iter().map(|(_, it)| it.total()).collect();
    totals.insert(place, worth.total());
    let shown: Vec<_> = frame
        .lines()
        .filter_map(|line| {
            line.split_once("TOTAL")?
                .1
                .trim_end_matches('▀')
                .trim()
                .parse::<i32>()
                .ok()
        })
        .collect();
    assert_eq!(shown, totals, "{frame}");
    assert!(frame.contains(&format!("{} GOT AWAY", crowd.escaped)));
    assert!(!shows(
        app,
        &letters::rows("COLONY"),
        (30, 73),
        super::summary::yellow()
    ));
}

#[test]
fn a_human_stands_among_the_traders_by_what_they_all_have() {
    for (place, escapee) in PLACES.into_iter().enumerate() {
        let mut app = revealed(escapee, LARGE);
        check_large(&app, place);
        app.insert_resource(SMALLEST);
        app.update();
        check_small(&app, place);
    }
}

#[test]
fn humans_who_come_first_have_the_crown_and_your_ship() {
    let app = revealed(PLACES[0], SMALLEST);
    let colony: i32 = ranked(&app).iter().map(|(_, it)| it.total()).sum();
    let said = "The humans win. They have bought your ship.";
    let line = bottom_line(&app);
    assert!(
        line.contains(&format!("{said} The colony comes to {colony}.")),
        "{line}"
    );
    assert_eq!(line_colour(&app), suit(0));
    assert_eq!([10, 22].map(|top| crowned(&app, top)), [6, 0]);
    assert!((6..13).any(|x| pixel(&app, x, 18) == grey()), "on a human");

    let app = revealed(PLACES[1], SMALLEST);
    assert_eq!([10, 22].map(|top| crowned(&app, top)), [6, 0]);
    assert!((6..13).any(|x| pixel(&app, x, 30) == grey()));
    assert!(!bottom_line(&app).contains("ship"));
}

#[test]
fn the_humans_have_their_row_even_with_nothing() {
    let mut app = ended([0; 3]);
    press_key(&mut app, character(' '));
    let frame = composed_frame(&app);
    assert!(
        frame.contains("0 GOT AWAY") && frame.contains("0 GOODS TAKEN"),
        "{frame}"
    );
}
