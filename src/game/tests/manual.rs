//! The manual: where it opens, how its pages turn, and that they show.

use super::summary::shows;
use super::*;
use crate::game::letters::Alphabet;
use crate::game::manual::{Page, Topic};

/// What the manual is open at, if it is.
fn page(app: &App) -> Option<Page> {
    match open(app) {
        Open::Manual { page, .. } => Some(page),
        _ => None,
    }
}

/// The topic the manual opens at now.
pub(super) fn opened(app: &mut App) -> Topic {
    press_key(app, character('?'));
    let Some(Page::About(topic)) = page(app) else {
        panic!("it opens at a topic and not at {:?}", page(app));
    };
    press_key(app, character('?'));
    assert_eq!(page(app), None, "the same key closes it");
    topic
}

#[test]
fn it_opens_at_what_is_going_on() {
    let mut app = title_app(Rules::standard(), Duration::ZERO, SMALLEST, 7);
    press_key(&mut app, character('?'));
    assert_eq!(page(&app), Some(Page::Cover), "nothing is going on");
    press_key(&mut app, Key::Escape);
    launch(&mut app);
    assert_eq!(opened(&mut app), Topic::Round);
    land(&mut app);
    assert_eq!(opened(&mut app), Topic::Winning);
    leave_table(&mut app);
    assert_eq!(opened(&mut app), Topic::LandRush);
    let mut seen = vec![];
    while !matches!(view(&app).phase, Phase::Standings { .. }) {
        let topic = opened(&mut app);
        if !seen.contains(&topic) {
            seen.push(topic);
        }
        updates(&mut app, 20);
        play_frame(&mut app);
    }
    for topic in [
        Topic::YourTurn,
        Topic::Base,
        Topic::Events,
        Topic::Production,
        Topic::Auction,
    ] {
        assert!(seen.contains(&topic), "{topic:?} in {seen:?}");
    }

    let mut app = self::app();
    until_your_turn(&mut app);
    walk_out(&mut app, Key::ArrowRight);
    assert_eq!(opened(&mut app), Topic::Humans);
}

#[test]
fn the_page_on_humans_opens_with_what_their_name_stands_for() {
    let rules = Rules::standard();
    let text = &Topic::Humans.text((&rules, &rules))[0];
    let name = "a S.A.P.I.E.N.: a Semi-Autonomous Primate for Industry, Extraction and Nepeta.";
    assert!(text.contains(name), "{text}");
}

#[test]
fn its_pages_turn_and_stop_at_both_ends_while_the_game_waits() {
    let mut app = app();
    let before = view(&app);
    press_key(&mut app, character('?'));
    for _ in 0..Topic::ALL.len() + 2 {
        press_key(&mut app, Key::ArrowLeft);
    }
    assert_eq!(page(&app), Some(Page::Cover));
    press_key(&mut app, Key::ArrowDown);
    assert_eq!(page(&app), Some(Page::Cover), "nothing to mark");
    for (key, there) in [
        (Key::ArrowRight, Page::Contents(Topic::Keys)),
        (Key::ArrowRight, Page::About(Topic::Keys)),
        (character('d'), Page::About(Topic::Winning)),
        (Key::ArrowDown, Page::About(Topic::Winning)),
        (character('a'), Page::About(Topic::Keys)),
    ] {
        press_key(&mut app, key);
        assert_eq!(page(&app), Some(there));
    }
    for _ in Topic::ALL {
        press_key(&mut app, Key::ArrowRight);
    }
    assert_eq!(page(&app), Some(Page::About(Topic::Prices)));
    press_key(&mut app, character(' '));
    assert_eq!(view(&app), before);
}

#[test]
fn space_shows_the_contents_and_opens_what_is_marked_there() {
    let mut app = app();
    press_key(&mut app, character('?'));
    for (key, there) in [
        (character(' '), Page::Contents(Topic::Winning)),
        (character(' '), Page::About(Topic::Winning)),
        (Key::Enter, Page::Contents(Topic::Winning)),
        (Key::ArrowDown, Page::Contents(Topic::Modes)),
        (character('w'), Page::Contents(Topic::Winning)),
        (Key::ArrowUp, Page::Contents(Topic::Keys)),
        (Key::Enter, Page::About(Topic::Keys)),
        (character(' '), Page::Contents(Topic::Keys)),
        (Key::ArrowLeft, Page::Cover),
        (character(' '), Page::Contents(Topic::Keys)),
        (Key::ArrowLeft, Page::Cover),
        (Key::Enter, Page::Contents(Topic::Keys)),
        (Key::ArrowUp, Page::Contents(Topic::Prices)),
        (Key::ArrowDown, Page::Contents(Topic::Keys)),
        (Key::ArrowUp, Page::Contents(Topic::Prices)),
        // The next page, whatever is marked.
        (Key::ArrowRight, Page::About(Topic::Keys)),
    ] {
        press_key(&mut app, key.clone());
        assert_eq!(page(&app), Some(there), "after {key:?}");
    }
    press_key(&mut app, character(' '));
    press_key(&mut app, Key::Escape);
    assert_eq!(page(&app), None, "from the contents too");
}

#[test]
fn the_contents_have_the_number_at_the_foot_of_each_page() {
    let mut app = app();
    let faint = Art::standard().book.faint;
    press_key(&mut app, character('?'));
    press_key(&mut app, character(' '));
    for _ in Topic::ALL {
        let Some(Page::Contents(topic)) = page(&app) else {
            panic!("{:?}", page(&app));
        };
        let frame = composed_frame(&app);
        let listed = format!("  {} ", topic.heading());
        let mut after = frame.lines().filter_map(|line| line.split_once(&listed));
        let (_, rest) = after.next().expect("it is listed");
        let number = rest.split_whitespace().next().unwrap();
        press_key(&mut app, character(' '));
        let foot = Alphabet::Print.rows(number);
        assert!(
            shows(&app, &foot, (10, 67), faint.into()),
            "{topic:?} on {number}"
        );
        press_key(&mut app, character(' '));
        press_key(&mut app, Key::ArrowDown);
    }
}

#[test]
fn from_the_pause_box_it_goes_back_to_it() {
    let mut app = app();
    press_key(&mut app, Key::Escape);
    press_key(&mut app, Key::ArrowDown);
    press_key(&mut app, character(' '));
    assert_eq!(page(&app), Some(Page::About(Topic::Winning)));
    press_key(&mut app, character(' '));
    press_key(&mut app, Key::ArrowUp);
    press_key(&mut app, Key::Escape);
    assert_eq!(open(&app), Open::Pause(1));
    press_key(&mut app, Key::Escape);
    press_key(&mut app, character('?'));
    press_key(&mut app, Key::Escape);
    assert_eq!(open(&app), Open::Nothing);
}

#[test]
fn it_covers_the_text_of_the_screen_and_leaves_the_edge_of_it() {
    // The summary has what every trader owns as terminal text.
    let mut app = app();
    let corners = [(1, 1), (142, 78)];
    let edge = corners.map(|(x, y)| pixel(&app, x, y));
    assert!(composed_frame(&app).contains("MONEY"));
    press_key(&mut app, character('?'));
    let frame = composed_frame(&app);
    for text in ["Each claims land", "SUMMARY", "Esc closes."] {
        assert!(frame.contains(text), "{text}: {frame}");
    }
    assert!(!frame.contains("MONEY"), "nothing shows through: {frame}");
    assert_eq!(corners.map(|(x, y)| pixel(&app, x, y)), edge);
    let book = Art::standard().book;
    let cover = Color::from(book.cover);
    assert_eq!([pixel(&app, 4, 4), pixel(&app, 139, 75)], [cover; 2]);
    let heading = Alphabet::Print.rows(Topic::Winning.heading());
    assert!(shows(&app, &heading, (10, 10), book.heading.into()));
    press_key(&mut app, Key::Escape);
    let frame = composed_frame(&app);
    assert!(frame.contains("MONEY"), "{frame}");
    assert!(!frame.contains("Each claims land"), "{frame}");
}

#[test]
fn a_large_window_has_no_terminal_text_in_it() {
    let mut app = sized_app(Duration::ZERO, LARGE);
    press_key(&mut app, character('?'));
    assert!(says(&mut app, "Left and Right turn the page. Esc closes."));
    assert!(says(&mut app, "Space shows the contents."));
    let frame = composed_frame(&app);
    assert!(!frame.contains("Each claims land"), "{frame}");
    let book = Art::standard().book;
    assert_eq!(pixel(&app, 8, 8), Color::from(book.cover));

    press_key(&mut app, character(' '));
    assert!(says(
        &mut app,
        "Up and Down go through the list. Esc closes."
    ));
    assert!(says(&mut app, "Space opens a page."));
    let frame = composed_frame(&app);
    assert!(!frame.contains("How to win"), "{frame}");
    // The second one on the right comes after 14 lines and a gap.
    for (group, at) in [("Your game", (18, 18)), ("Trade", (154, 105))] {
        let rows = Alphabet::Print.rows(group);
        assert!(shows(&app, &rows, at, book.heading.into()), "{group}");
    }
}
