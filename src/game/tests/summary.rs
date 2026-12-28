//! The summary between rounds and our own letters, read back from the pixels.

use std::collections::HashSet;

use super::ending::bottom_line;
use super::*;
use crate::game::art::PAW;
use crate::game::letters::{self, INK};
use crate::game::summary;
use crate::sim::{StandingRules, Worth};

const CAPITALS_AND_DIGITS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";

fn rules() -> StandingRules {
    Rules::standard().standings
}

pub fn yellow() -> Color {
    Art::standard().summary.title.into()
}

/// Whether these rows are in this colour with their top left pixel at (x, y)
/// of the world view, and nothing else of that colour is between them.
pub fn shows(app: &App, rows: &[String], (x, y): (usize, usize), colour: Color) -> bool {
    rows.iter().enumerate().all(|(down, row)| {
        let mut pixels = row.chars().enumerate();
        pixels.all(|(across, pixel_is)| {
            let there = pixel(app, (x + across) as u16, (y + down) as u16);
            (there == colour) == (pixel_is == INK)
        })
    })
}

/// Every trader and what they have, the highest standing first.
pub(super) fn ranked(app: &App) -> Vec<(SeatId, Worth)> {
    let colony = view(app).colony;
    let mut traders = SeatId::ALL.map(|seat| (seat, colony.worth(seat, &rules())));
    traders.sort_by_key(|(_, worth)| -worth.total());
    traders.to_vec()
}

pub(super) fn after_a_round(size: TerminalSize) -> App {
    let mut app = sized_app(Duration::ZERO, size);
    play_round(&mut app);
    app.update();
    app
}

#[test]
fn every_letter_is_whole_and_no_two_are_alike() {
    let mut seen = HashSet::new();
    for letter in CAPITALS_AND_DIGITS.chars() {
        let rows = letters::rows(&letter.to_string());
        assert_eq!(rows.len(), letters::HEIGHT);
        let width = rows[0].len();
        assert!((6..=7).contains(&width), "{letter} is {width} wide");
        assert!(rows.iter().all(|row| row.len() == width), "{letter}");
        // A zero is an O, as nothing puts them side by side.
        assert!(seen.insert(rows) || letter == '0', "{letter}");
    }
    assert_eq!(letters::rows("A 1")[0], ".####........##..");
    assert_eq!(letters::spread("L", "1", 20)[4], "######........######");
    assert_eq!(letters::enlarged(&["#.".into()], 2), ["##..", "##.."]);
}

#[test]
fn the_parts_of_a_standing_add_up_to_it() {
    let app = after_a_round(SMALLEST);
    let colony = view(&app).colony;
    for seat in SeatId::ALL {
        let Worth {
            credits,
            land,
            goods,
            humans,
        } = colony.worth(seat, &rules());
        let standing = colony.holding(seat).standing;
        assert_eq!(credits + land + goods + humans, standing);
    }
    assert!(ranked(&app)[0].1.land > 0);
}

#[test]
fn a_large_window_has_every_line_in_letters() {
    let app = after_a_round(LARGE);
    let title = letters::enlarged(&letters::rows("AFTER ROUND 1"), 2);
    let left = (288 - title[0].len()) / 2;
    assert!(shows(&app, &title, (left, 2), yellow()));
    let mut colony = 0;
    for (rank, (seat, worth)) in ranked(&app).into_iter().enumerate() {
        colony += worth.total();
        let lines = [
            ("MONEY", worth.credits),
            ("LAND", worth.land),
            ("GOODS", worth.goods),
            ("HUMANS", worth.humans),
            ("TOTAL", worth.total()),
        ];
        for (line, (label, credits)) in lines.into_iter().enumerate() {
            let rows = letters::spread(label, &credits.to_string(), 136);
            let at = (40, 16 + 33 * rank + 6 * line);
            assert!(shows(&app, &rows, at, suit(seat.0.into())), "{label}");
        }
    }
    let rows = letters::spread("COLONY", &colony.to_string(), 136);
    assert!(shows(&app, &rows, (40, 150), yellow()));
    let frame = composed_frame(&app);
    assert!(
        !frame.contains("GREEN") && !frame.contains("MONEY"),
        "no names, no text"
    );
}

#[test]
fn a_small_window_has_the_title_in_letters_and_the_traders_in_text() {
    let app = after_a_round(SMALLEST);
    let title = letters::rows("AFTER ROUND 1");
    let left = (144 - title[0].len()) / 2;
    assert!(shows(&app, &title, (left, 1), yellow()));
    let frame = composed_frame(&app);
    let mut from = 0;
    for (_, worth) in ranked(&app) {
        // In order from the top, so each is looked for below the last.
        let total = format!("TOTAL{:>53}", worth.total());
        from += frame[from..].find(&total).expect("in order") + total.len();
    }
}

#[test]
fn a_small_window_has_room_for_what_a_colony_comes_to_in_the_end() {
    for credits in [700, 7000] {
        let mut rules = Rules::standard();
        rules.credits = credits;
        let mut app = ruled_app(rules, Duration::ZERO, SMALLEST, 7);
        app.update();
        let colony: i32 = ranked(&app).iter().map(|(_, worth)| worth.total()).sum();
        let rows = letters::rows(&format!("COLONY {colony}"));
        let left = (144 - rows[0].len()) / 2;
        assert!(shows(&app, &rows, (left, 73), yellow()), "{colony}");
    }
}

#[test]
fn the_first_trader_wears_the_fur_of_their_race() {
    let app = app();
    assert_eq!(pixel(&app, 8, 12), first_brow(&app));
}

#[test]
fn prices_beside_the_cats_are_letters_only_where_there_is_room() {
    let price_at = |size| {
        let mut app = sized_app(Duration::ZERO, size);
        leave_table(&mut app);
        run_to_bidding(&mut app);
        let offer = |app: &App| market(app).offer(SEAT).map(crate::sim::credits);
        write_key(&mut app, Key::ArrowDown);
        while offer(&app).is_none() {
            app.update();
        }
        write_release(&mut app, Key::ArrowDown);
        updates(&mut app, 3);
        let price = offer(&app).unwrap();
        (app, price)
    };
    let (app, price) = price_at(LARGE);
    let rows = letters::rows(&price.to_string());
    let text = Art::standard().hall.text.into();
    // Right of your cat, in the column after the store's.
    let is_there = (0..150).any(|y| shows(&app, &rows, (78, y), text));
    assert!(is_there, "{price}");
    let beside = |app: &App, row: u16| {
        let cell = composed_buffer(app).cell((78, row));
        cell.is_some_and(|cell| cell.symbol().chars().all(|it| it.is_ascii_digit()))
    };
    assert!((1..76).all(|row| !beside(&app, row)), "and not in text");

    let (app, _) = price_at(SMALLEST);
    let drawn = |y| (41..60).any(|x| pixel(&app, x, y) == text);
    assert!(!(0..70).any(drawn), "nor over the text");
}

/// The first summary of a game on a server, in which a rival goes by the longest name
/// there is, and this player and the bots by none.
fn with_a_name(size: TerminalSize, name: &str) -> App {
    let hall = super::online::hall();
    let (mut app, _rival) = super::online::at_table(&hall, size, name);
    for _ in 0..2_000 {
        if matches!(view(&app).phase, Phase::Standings { .. }) {
            break;
        }
        super::online::pass(&mut app, &hall, 1);
    }
    app.update();
    app
}

#[test]
fn people_on_a_server_have_their_names_before_the_total() {
    let app = with_a_name(SMALLEST, "ANN");
    let frame = composed_frame(&app);
    let names = |text: &str| frame.matches(text).count();
    assert_eq!(
        (names("ANN TOTAL "), names("TOTAL ")),
        (1, SEATS),
        "{frame}"
    );
    let ranked = ranked(&app);
    let (_, worth) = ranked.iter().find(|(seat, _)| *seat == SeatId(1)).unwrap();
    let total = format!("ANN TOTAL{:>49}", worth.total());
    assert!(frame.contains(&total), "{frame}");
}

#[test]
fn the_widest_name_ends_before_the_face_of_whoever_leads() {
    let mut app = with_a_name(LARGE, "WWWWWWWW");
    let mut play = app.world_mut().resource_mut::<Play>();
    play.stage(|view| {
        view.colony.round = 1;
        view.colony.holdings[1].credits = 99_000;
        view.colony.holdings[1].standing = 99_000;
    });
    app.update();
    let (_, worth) = ranked(&app)[0];
    let total = worth.total().to_string();
    assert_eq!(total.len(), 5);
    let line = letters::spread("WWWWWWWW TOTAL", &total, 136);
    assert!(shows(&app, &line, (40, 16 + 6 * 4), suit(1)));
    let layout = screen(&app);
    let art = Art::standard();
    let hung = crate::game::summary::hung(app.world().resource::<Play>(), &art, &layout).unwrap();
    // The frame is two pixels wide.
    assert!(40 + line[0].len() < hung.at.0 as usize - 2, "{:?}", hung.at);
}

#[test]
fn a_paw_print_stands_beside_everybody_who_has_gone_on() {
    for size in [SMALLEST, LARGE] {
        let mut app = after_a_round(size);
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
        let table = [(SeatId(0), true), (SeatId(2), true), (SeatId(3), false)];
        app.world_mut().resource_mut::<Play>().stage(|view| {
            view.people = [true, false, true, true];
            for (seat, is_ready) in table {
                view.ready[usize::from(seat.0)] = is_ready;
            }
        });
        app.update();
        let layout = screen(&app);
        let paw = layout.sprites().rows(PAW);
        let paw: Vec<String> = paw.iter().map(|row| row.replace('a', "#")).collect();
        for (rank, (seat, _)) in ranked(&app).into_iter().enumerate() {
            let ((left, top), _) = summary::cat_place(&layout, rank);
            let factor = layout.sprites().factor();
            let from_cat = if factor == 1 { (9.0, 4.0) } else { (20.0, 8.0) };
            let at = ((left + from_cat.0) as usize, (top + from_cat.1) as usize);
            let is_there = shows(&app, &paw, at, suit(seat.0.into()));
            assert_eq!(is_there, [0, 2].contains(&seat.0), "{seat:?} at {rank}");
        }
        if size == SMALLEST {
            let line = bottom_line(&app);
            assert!(line.contains("Waiting for Purple."), "{line}");
        }
    }
}

#[test]
fn there_is_a_clock_only_while_somebody_else_reads_too() {
    let mut app = after_a_round(SMALLEST);
    let mut play = app.world_mut().resource_mut::<Play>();
    assert_eq!(play.time_left(), None);
    play.stage(|view| view.people[2] = true);
    assert!(play.time_left().is_some());
}
