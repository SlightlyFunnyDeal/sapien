//! That every page fits every window, and that what it says can be printed and is true.

use super::*;
use crate::game::layout::screen_layout;
use crate::game::tests::window;
use crate::sim::{Difficulty, Mode};

/// The book in windows with room for plots of every size.
fn books() -> impl Iterator<Item = (u16, Pages)> {
    (16..=70).map(|plot| {
        let window = window(plot);
        let layout = screen_layout(window.cols, window.rows).unwrap();
        (plot, Pages::new(&layout))
    })
}

#[test]
fn every_page_fits_every_window() {
    let rules = Rules::standard();
    for (plot, pages) in books() {
        assert!(pages.width() >= PICTURE.0 * pages.sprites.factor());
        for topic in Topic::ALL {
            let end = pages.margin + pages.alphabet().width(topic.heading());
            assert!(end + 2 <= (pages.size.0 - FOLD) / 2, "{topic:?} at {plot}");
            if pages.is_printed() {
                let mut paint = Paint::new(pages.size, Color::Black);
                let end = printed(
                    &mut paint,
                    &pages,
                    &topic.text((&rules, &rules)),
                    Color::White,
                );
                assert!(end + 3 < pages.foot(), "{topic:?} ends at {end} at {plot}");
            } else {
                let lines = typed(topic, (&rules, &rules), pages.width());
                let rows = pages.cells(Leaf::Right).height.into();
                assert!(lines.len() <= rows, "{topic:?} at {plot}");
            }
        }
    }
}

#[test]
fn the_contents_fit_every_window() {
    let art = Art::standard();
    for (plot, pages) in books() {
        // What a topic is set in by, and a gap before its number.
        let around = 8;
        for topic in Topic::ALL {
            let number = topic.number().to_string();
            let wide = if pages.is_printed() {
                Alphabet::Print.width(topic.heading()) + Alphabet::Print.width(&number)
            } else {
                topic.heading().len() + number.len()
            };
            assert!(wide + around <= pages.width(), "{topic:?} at {plot}");
        }
        if pages.is_printed() {
            let mut paint = Paint::new(pages.size, Color::Black);
            let end = contents::print(&mut paint, &pages, Topic::Keys, &art);
            assert!(end + 3 < pages.foot(), "ends at {end} at {plot}");
        } else {
            for leaf in Leaf::ALL {
                let lines = contents::typed(leaf, Topic::Keys, pages.width(), &art);
                assert!(lines.len() <= pages.cells(leaf).height.into(), "at {plot}");
                let wide = lines.iter().map(Line::width).max();
                assert_eq!(wide, Some(pages.width()), "a bar from edge to edge");
            }
        }
    }
}

#[test]
fn the_book_fills_its_cells_at_every_page() {
    let (art, rules) = (Art::standard(), Rules::standard());
    let topics = Topic::ALL.into_iter().map(Page::About);
    let all = [Page::Cover, Page::Contents(Topic::Keys)];
    for (plot, pages) in books().filter(|(plot, _)| plot % 9 == 5) {
        for page in all.into_iter().chain(topics.clone()) {
            let of = (&rules, &rules, WorldId::default());
            let (rows, palette) = bound(&pages, page, of, &art);
            let rows = fitted(&rows, &pages);
            let size = (pages.area.width.into(), usize::from(pages.area.height) * 2);
            assert_eq!(sprite::size(&rows), size, "{page:?} at {plot}");
            assert!(rows.iter().all(|row| row.len() == size.0));
            let has_picture = matches!(page, Page::About(_));
            assert!(!has_picture || palette.len() > 6, "{page:?} has a picture");
        }
    }
}

#[test]
fn no_two_numbers_have_one_key() {
    let mut keys: Vec<_> = pages::all_numbers(&Rules::standard())
        .into_iter()
        .map(|(key, _)| key)
        .collect();
    keys.sort_unstable();
    assert!(keys.is_sorted_by(|one, next| one < next), "{keys:?}");
}

#[test]
fn the_numbers_are_the_rules_and_every_character_has_a_letter() {
    let mut rules = Rules::standard();
    rules.turn.human_price = 91;
    let base = Topic::Base.text((&rules, &rules)).concat();
    assert!(base.contains("Depot: humans, 91 each."), "{base}");
    for topic in Topic::ALL {
        for text in topic.text((&rules, &rules)) {
            assert!(!text.contains(['{', '}']), "{topic:?}: {text}");
            assert!(Alphabet::Print.is_drawable(&text), "{topic:?}: {text}");
        }
    }
}

#[test]
fn what_it_says_without_a_number_is_so_too() {
    let rules = Rules::standard();
    let made = rules.production.upgrade;
    assert_eq!(made, 1, "so does a human for each visit to The Vet");
    let penal = rules.on(&World::of(WorldId::PenalColony));
    let [uneasy, angry, _] = penal.unrest.moods;
    let start = penal.unrest.start;
    assert!((uneasy..angry).contains(&start), "uneasy from the start");
}

#[test]
fn it_tells_each_mode_as_it_is_whichever_is_played() {
    let given = Rules::standard();
    let quick = given.played(Difficulty::Standard, Mode::Quick);
    let modes = Topic::Modes.text((&quick, &given));
    assert!(modes[0].contains("is 9 rounds"), "{}", modes[0]);
    assert!(modes[1].contains("is 5 rounds"), "{}", modes[1]);
    let winning = Topic::Winning.text((&quick, &given));
    assert!(winning[1].contains("After 5 rounds"), "{}", winning[1]);
}
