//! A quick game on screen: what it leaves out, and what is said of that.

use super::port::{walk_along, walk_to};
use super::title::{mark, setting, titled};
use super::*;
use crate::game::manual;
use crate::game::menu::Entry;
use crate::game::news::what_happened;
use crate::game::port::{Stock, rows};
use crate::game::settings::{MODE, Settings};
use crate::sim::{
    ColonyEvent, Difficulty, Doors, Good, Hands, Happening, Mode, PlotId, Race, Room,
};

/// The rules for a quick game.
fn quick() -> Rules {
    Rules::standard().played(Difficulty::Standard, Mode::Quick)
}

fn quick_app(size: TerminalSize) -> App {
    ruled_app(quick(), Duration::ZERO, size, 7)
}

#[test]
fn the_marked_mode_is_explained_and_no_other_row_but_the_world_s() {
    let mut app = setting(SMALLEST);
    let line = "Quick. 5 rounds and no Nepeta.";
    for row in 0..=MODE {
        assert_eq!(open(&app), Open::Settings(row));
        assert!(!says(&mut app, line));
        press_key(&mut app, Key::ArrowDown);
    }
    press_key(&mut app, Key::ArrowUp);
    assert!(says(&mut app, "Standard. 9 rounds on one world"));
    press_key(&mut app, Key::ArrowRight);
    assert!(says(&mut app, line));
    assert!(composed_frame(&app).contains("<    QUICK     >"));
}

#[test]
fn a_race_s_purse_is_told_as_it_is_in_the_mode_that_is_set() {
    let line = |mode| {
        let rules = Rules::standard().played(Difficulty::Standard, mode);
        manual::race(Race::Persian, &rules)
    };
    assert!(line(Mode::Standard).contains("400 more credits"));
    assert!(line(Mode::Quick).contains("200 more credits"));

    let mut app = titled(SMALLEST);
    app.world_mut().resource_mut::<Settings>().mode = Mode::Quick;
    mark(&mut app, Entry::Start);
    press_key(&mut app, Key::Enter);
    press_key(&mut app, Key::Enter);
    // In the middle of the third row.
    for key in [Key::ArrowDown, Key::ArrowDown, Key::ArrowRight] {
        press_key(&mut app, key);
    }
    assert!(says(&mut app, "Persian."), "{}", composed_frame(&app));
    assert!(says(&mut app, "200 more credits"));
}

#[test]
fn both_rooms_for_nepeta_have_boards_and_nothing_in_them() {
    let stock = Stock {
        humans: 3,
        human_price: 80,
        outfit_price: 25,
        visit: Some(3),
    };
    let doors = Doors {
        west: true,
        east: true,
    };
    let layout = screen_layout(SMALLEST.cols, SMALLEST.rows).unwrap();
    let [usual, shut] =
        [Rules::standard(), quick()].map(|rules| rows(&layout, &rules, doors, stock));
    for room in Room::ALL {
        let area = room.area();
        let inks = |base: &[String]| {
            let rows = &base[area.top as usize..area.bottom() as usize];
            let mut inks: Vec<char> = rows
                .iter()
                .flat_map(|row| row[area.left as usize..area.right() as usize].chars())
                .collect();
            inks.sort_unstable();
            inks.dedup();
            inks
        };
        let is_shut = matches!(room, Room::Survey | Room::Outfitter(Good::Nepeta));
        assert!(inks(&usual).len() > 1, "{room:?}");
        if is_shut {
            assert_eq!(inks(&shut), ['d', 'u'], "{room:?}");
        } else {
            assert_eq!(inks(&shut), inks(&usual), "{room:?}");
        }
    }
}

#[test]
fn a_quick_game_speaks_of_three_goods() {
    for size in [SMALLEST, LARGE] {
        let mut app = quick_app(size);
        until_your_turn(&mut app);
        assert!(says(&mut app, "CLOSED") || size == LARGE);
        if size == SMALLEST {
            let frame = composed_frame(&app);
            assert!(
                frame.contains("Alloy 0") && !frame.contains("Nepeta"),
                "{frame}"
            );
            assert_eq!(frame.matches("CLOSED").count(), 2, "{frame}");
        }
        walk_to(&mut app, Room::Depot);
        press_key(&mut app, character(' '));
        assert!(matches!(your_turn(&app).hands, Hands::Human { .. }));
        walk_along(&mut app, Room::Depot.floor().middle().x);
        updates(&mut app, 60);
        assert!(
            says(&mut app, "an outfit. The three rooms"),
            "{}",
            composed_frame(&app)
        );
    }
}

#[test]
fn a_quake_and_a_rock_have_a_line_without_nepeta() {
    let app = quick_app(SMALLEST);
    let play = app.world().resource::<Play>();
    let struck = vec![PlotId(20)];
    for (event, words) in [
        (ColonyEvent::GravityQuake, "The cats landed on their feet."),
        (ColonyEvent::Collision, "The hole is empty."),
    ] {
        let struck = struck.clone();
        let line = what_happened(&Happening { event, struck }, play);
        assert!(line.ends_with(words) && !line.contains("Nepeta"), "{line}");
    }
}
