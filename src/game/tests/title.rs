//! The title's menu, what its rows open, and the settings' box.

use super::*;
use crate::game::art::CAT_ASLEEP;
use crate::game::manual::Page;
use crate::game::menu::{Entry, entries};
use crate::game::panel::Panel;
use crate::game::settings::BACK;
use crate::game::title::Picture;
use bevy_ecs::prelude::With;

/// The title once its menu shows.
pub(super) fn titled(size: TerminalSize) -> App {
    let mut app = title_app(Rules::standard(), Duration::ZERO, size, 7);
    updates(&mut app, 50);
    app
}

/// The title with the settings open.
pub(super) fn setting(size: TerminalSize) -> App {
    let mut app = titled(size);
    mark(&mut app, Entry::Settings);
    press_key(&mut app, Key::Enter);
    assert_eq!(open(&app), Open::Settings(0));
    app
}

pub(super) fn mark(app: &mut App, entry: Entry) {
    while menu(app) != Menu::Title(entry) {
        press_key(app, Key::ArrowDown);
    }
}

/// The box's rows and the pixel of the world view its top left is at.
pub(super) fn boxed(app: &mut App) -> (Vec<String>, (usize, usize)) {
    let mut panels = app
        .world_mut()
        .query_filtered::<(&PixelBlock, &bevy_transform::components::Transform), With<Panel>>();
    let (sprite, at) = panels.single(app.world()).unwrap();
    let at = covered(&screen(app), sprite, at);
    (sprite.rows.clone(), (at.x.into(), at.y.into()))
}

#[test]
fn space_and_enter_open_what_is_marked() {
    for go_on in [character(' '), Key::Enter] {
        let mut app = titled(SMALLEST);
        press_key(&mut app, go_on.clone());
        assert_eq!(menu(&app), Menu::Suit(Suit::Red));
        press_key(&mut app, Key::Escape);

        mark(&mut app, Entry::Manual);
        press_key(&mut app, go_on.clone());
        let (page, under) = (Page::Cover, None);
        assert_eq!(open(&app), Open::Manual { page, under });
        press_key(&mut app, Key::Escape);
        let there = (open(&app), menu(&app));
        assert_eq!(there, (Open::Nothing, Menu::Title(Entry::Manual)));

        mark(&mut app, Entry::Settings);
        press_key(&mut app, go_on.clone());
        assert_eq!(open(&app), Open::Settings(0));
        press_key(&mut app, Key::Escape);
        let there = (open(&app), menu(&app));
        assert_eq!(there, (Open::Nothing, Menu::Title(Entry::Settings)));

        mark(&mut app, Entry::Exit);
        assert_eq!(app.should_exit(), None);
        press_key(&mut app, go_on);
        assert_eq!(app.should_exit(), Some(AppExit::Success));
    }
}

#[test]
fn before_the_name_is_whole_the_mark_stays_and_space_still_starts() {
    let mut app = title_app(Rules::standard(), Duration::ZERO, SMALLEST, 7);
    press_key(&mut app, Key::ArrowDown);
    assert_eq!(menu(&app), Menu::default());
    press_key(&mut app, character(' '));
    assert_eq!(menu(&app), Menu::Suit(Suit::Red));
    press_key(&mut app, Key::Escape);
    updates(&mut app, 50);
    press_key(&mut app, character(' '));
    press_key(&mut app, Key::Escape);
    app.update();
    let frame = composed_frame(&app);
    assert!(frame.contains("> START <"), "still whole: {frame}");
}

#[test]
fn a_held_key_goes_no_further_than_one_screen() {
    let mut app = titled(SMALLEST);
    write_key(&mut app, Key::Enter);
    updates(&mut app, 10);
    write_repeat(&mut app, Key::Enter);
    app.update();
    write_release(&mut app, Key::Enter);
    app.update();
    assert_eq!(menu(&app), Menu::Suit(Suit::Red));
}

#[test]
fn esc_goes_back_and_opens_no_box_before_a_game() {
    let mut app = titled(SMALLEST);
    press_key(&mut app, Key::Enter);
    press_key(&mut app, Key::ArrowRight);
    press_key(&mut app, Key::Enter);
    for back in [Menu::Suit(Suit::Blue), Menu::default(), Menu::default()] {
        press_key(&mut app, Key::Escape);
        assert_eq!((open(&app), menu(&app)), (Open::Nothing, back));
    }
    assert_eq!(app.should_exit(), None);
}

#[test]
fn enter_does_nothing_in_a_game() {
    let mut app = app();
    let table = view(&app).phase;
    press_key(&mut app, Key::Enter);
    updates(&mut app, 3);
    assert!(matches!(table, Phase::Standings { .. }));
    assert!(matches!(view(&app).phase, Phase::Standings { .. }));
}

#[test]
fn the_warning_waits_until_the_key_that_chose_is_up() {
    for size in [SMALLEST, LARGE] {
        for key in [character(' '), Key::Enter] {
            let mut app = titled(size);
            reports_releases(&mut app, false);
            write_key(&mut app, key.clone());
            app.update();
            assert_eq!(menu(&app), Menu::Suit(Suit::Red));
            assert!(says(&mut app, "Your suit is your colour"), "{size:?}");
            write_release(&mut app, key);
            app.update();
            assert!(says(&mut app, "Walking is less exact here."), "{size:?}");
            let page = "slightlyfunnydeal.github.io/sapien.";
            assert!(says(&mut app, page), "whole, and on one row in {size:?}");
        }
    }
}

/// Checks that the menu's rows, the first of them marked, are under the parade.
pub(super) fn has_rows(app: &App, entries: &[Entry]) {
    let frame = composed_frame(app);
    let rows: Vec<_> = frame.lines().collect();
    let under = usize::from(crate::game::title::under_parade(&screen(app)));
    let marked = format!("> {} <", entries[0].name());
    let first = rows.iter().position(|row| row.contains(&marked));
    let first = first.expect("it shows");
    assert!(first >= under && first + entries.len() < rows.len());
    for (at, entry) in entries.iter().enumerate() {
        assert!(rows[first + at].contains(entry.name()), "{frame}");
    }
}

#[test]
fn the_menu_is_under_the_parade_and_gives_way_to_what_opens() {
    let mut app = titled(SMALLEST);
    has_rows(&app, &entries(false, false));
    assert!(!composed_frame(&app).contains("DIFFICULTY"));
    press_key(&mut app, character('?'));
    assert!(!composed_frame(&app).contains("START"));

    let mut app = titled(LARGE);
    assert!(!composed_frame(&app).contains("START"), "no text");
    // The marked row is in a colour nothing else in the world view has.
    let bright = Color::from(Art::standard().menu.prompt);
    let world = world_view(&app);
    let bright_rows = |app: &App| -> Vec<u16> {
        let is_bright = |y: &u16| (0..world.width).any(|x| pixel(app, x, *y) == bright);
        (0..2 * world.height).filter(is_bright).collect()
    };
    let start = bright_rows(&app);
    let parade_end = 2 * (crate::game::title::under_parade(&screen(&app)) - world.y);
    assert!(
        start.len() == 5 && start[0] >= parade_end,
        "{start:?} under {parade_end}"
    );
    press_key(&mut app, Key::ArrowDown);
    assert_eq!(bright_rows(&app)[0], start[0] + 7, "the next row");
}

#[test]
fn the_settings_are_for_the_next_game() {
    let mut app = setting(SMALLEST);
    let frame = composed_frame(&app);
    for text in [
        "WORLD        <  TEMPERATE   >",
        "DIFFICULTY       STANDARD",
        "MODE             STANDARD",
        " BACK ",
    ] {
        assert!(frame.contains(text), "{text} in {frame}");
    }
    assert!(!frame.contains("START"), "{frame}");
    // Left twice goes round to Ruthless, then each way of changing a value.
    press_key(&mut app, Key::ArrowDown);
    press_key(&mut app, Key::ArrowLeft);
    press_key(&mut app, Key::ArrowLeft);
    for key in [Key::ArrowRight, character(' '), Key::Enter] {
        press_key(&mut app, Key::ArrowDown);
        press_key(&mut app, key);
    }
    app.update();
    let frame = composed_frame(&app);
    for value in ["RUTHLESS", "QUICK", "2X", "<   NO MUSIC   >"] {
        assert!(frame.contains(value), "{value} in {frame}");
    }
    press_key(&mut app, Key::ArrowDown);
    assert_eq!(open(&app), Open::Settings(BACK));
    press_key(&mut app, Key::ArrowRight);
    assert!(composed_frame(&app).contains("> BACK <"));
    press_key(&mut app, Key::Enter);
    assert_eq!(open(&app), Open::Nothing);
    mark(&mut app, Entry::Start);

    launch(&mut app);
    let play = app.world().resource::<Play>();
    let ruthless = &play.rules().difficulty.ruthless;
    assert_eq!(play.rules().rounds, 5);
    assert_eq!(play.rules().bots.look_ticks, ruthless.look_ticks);
    assert_eq!(play.speed, 2);
    assert_eq!(sound(&app), Sound::NoMusic);
}

#[test]
fn two_quick_taps_are_two_and_a_held_key_is_one() {
    let mut app = titled(SMALLEST);
    // As plurimus hands on two taps that came in one frame.
    write_key(&mut app, Key::ArrowDown);
    write_repeat(&mut app, Key::ArrowDown);
    app.update();
    assert_eq!(menu(&app), Menu::Title(Entry::Settings));
    write_release(&mut app, Key::ArrowDown);
    write_key(&mut app, Key::ArrowUp);
    updates(&mut app, 10);
    for _ in 0..30 {
        write_repeat(&mut app, Key::ArrowUp);
        app.update();
    }
    assert_eq!(menu(&app), Menu::Title(Entry::Manual));
}

#[test]
fn only_a_real_press_changes_a_setting_and_m_works_in_the_box() {
    let mut app = setting(SMALLEST);
    write_key(&mut app, Key::ArrowRight);
    updates(&mut app, 10);
    write_repeat(&mut app, Key::ArrowRight);
    app.update();
    write_release(&mut app, Key::ArrowRight);
    updates(&mut app, 2);
    assert!(composed_frame(&app).contains("DESERT"), "one step");
    press_key(&mut app, Key::ArrowUp);
    assert_eq!(open(&app), Open::Settings(BACK), "round and round");
    for next in [Sound::NoMusic, Sound::Off, Sound::On] {
        press_key(&mut app, character('m'));
        assert_eq!(sound(&app), next);
    }
    press_key(&mut app, Key::ArrowUp);
    press_key(&mut app, Key::ArrowLeft);
    assert_eq!(sound(&app), Sound::Off, "and the other way");
}

#[test]
fn the_box_keeps_clear_of_the_name_and_the_edge_with_a_cat_on_it() {
    for size in [SMALLEST, LARGE, TerminalSize::new(200, 60), window(40)] {
        let mut app = setting(size);
        let layout = screen(&app);
        let factor = layout.sprites().factor();
        let corner = crate::game::summary::corner(&layout).1 as usize;
        let name_ends = corner + (11 + 2 * letters::HEIGHT) * factor;
        let mut looks = vec![];
        for _ in 0..50 {
            app.update();
            let (rows, (left, top)) = boxed(&mut app);
            assert!(top >= name_ends, "{size:?}: {top} under {name_ends}");
            let bottom = top + rows.len();
            assert!(bottom + 6 <= layout.pixels().1, "{size:?}: {bottom}");
            let right = left + rows[0].len();
            let spare = layout.pixels().0 - right;
            assert!(left.abs_diff(spare) <= 1, "in the middle: {left} {spare}");
            assert!(rows.concat().contains('n'), "the cat's nose");
            if !looks.contains(&rows) {
                looks.push(rows);
            }
        }
        assert_eq!(looks.len(), 4, "a dream comes and goes: {size:?}");
        let breaths = CAT_ASLEEP.map(|frame| layout.sprites().rows(frame));
        for (breath, other) in [(0, 1), (1, 0)] {
            let own = breaths[breath]
                .iter()
                .find(|row| !breaths[other].contains(row));
            let back = own.unwrap().trim_matches('.');
            let is_seen = |rows: &Vec<String>| rows.iter().any(|row| row.contains(back));
            assert!(looks.iter().any(is_seen), "{size:?}: breath {breath}");
        }
    }
}

#[test]
fn the_parade_rests_while_the_settings_are_open() {
    // Whether anyone comes by in a while.
    let walks = |app: &mut App| {
        (0..200).any(|_| {
            app.update();
            let mut pictures = app.world_mut().query::<(&Picture, &PixelBlock)>();
            pictures.iter(app.world()).any(|(picture, sprite)| {
                matches!(picture, Picture::Figure(_) | Picture::Prop(_)) && !sprite.rows.is_empty()
            })
        })
    };
    for size in [SMALLEST, LARGE] {
        let mut app = titled(size);
        assert!(walks(&mut app));
        mark(&mut app, Entry::Settings);
        press_key(&mut app, Key::Enter);
        assert!(!walks(&mut app));
        press_key(&mut app, Key::Escape);
        assert!(walks(&mut app));
    }
}

#[test]
fn in_a_large_window_the_settings_are_in_letters() {
    let mut app = setting(LARGE);
    assert!(!composed_frame(&app).contains("DIFFICULTY"), "no text");
    let (rows, _) = boxed(&mut app);
    for (text, ink) in [
        ("SETTINGS", 'T'),
        ("WORLD", 'B'),
        ("TEMPERATE", 'B'),
        ("DIFFICULTY", 'D'),
        ("STANDARD", 'D'),
        ("MODE", 'D'),
        ("STANDARD", 'D'),
        ("BACK", 'D'),
    ] {
        assert!(contains(&rows, text, ink, 'I'), "{text}");
    }
    for _ in 0..BACK {
        press_key(&mut app, Key::ArrowDown);
    }
    app.update();
    let (rows, _) = boxed(&mut app);
    assert!(contains(&rows, "> BACK <", 'B', 'I'));
    assert!(contains(&rows, "DIFFICULTY", 'D', 'I'));
    press_key(&mut app, character(' '));
    app.update();
    assert_eq!(open(&app), Open::Nothing);
}
