//! The intro: when it plays, what its keys do and what is kept of it.

use super::cue::{count, forget, listen, volumes};
use super::ending::bottom_line;
use super::online::{Door, hall};
use super::opening::asked;
use super::saves::{Drawer, run_with};
use super::title::{mark, titled};
use super::*;
use crate::game::Storage;
use crate::game::menu::Entry;
use crate::game::online::Online;
use crate::game::{Effect, Tune};
use crate::sim::Race;

/// How many frames a minute has.
const MINUTE: u32 = 60 * 20;

/// The start of a run that keeps things in `drawer`.
fn first(drawer: &Drawer) -> App {
    let mut app = App::new();
    app.insert_resource(Storage::new(drawer.clone()));
    started(app, Rules::standard(), Duration::ZERO, (SMALLEST, 7))
}

/// The line under the picture as far as it is there.
fn told(app: &App) -> String {
    bottom_line(app).trim_end().to_owned()
}

/// Leaves it, if it is up.
pub(super) fn leave_it(app: &mut App) {
    if menu(app) == Menu::Intro {
        press_key(app, Key::Escape);
    }
}

#[test]
fn it_is_told_once_and_leads_to_the_title() {
    let drawer = Drawer::default();
    let mut app = first(&drawer);
    let mut frames = 0;
    while menu(&app) == Menu::Intro {
        app.update();
        frames += 1;
    }
    assert!((1110..1160).contains(&frames), "{frames} frames");
    assert_eq!(menu(&app), Menu::Title(Entry::Start));
    assert_eq!(told(&app), "");
    // The name starts to fill in only now.
    updates(&mut app, 20);
    assert!(!says(&mut app, "START"));
    updates(&mut app, 30);
    assert!(says(&mut app, "START"));
    assert!(is_title(&first(&drawer)));
}

#[test]
fn esc_leaves_it_for_good_and_a_run_that_is_killed_does_not() {
    let drawer = Drawer::default();
    let mut app = first(&drawer);
    press_key(&mut app, character('m'));
    drop(app);
    let mut app = first(&drawer);
    assert_eq!((menu(&app), sound(&app)), (Menu::Intro, Sound::NoMusic));
    press_key(&mut app, Key::Escape);
    assert!(is_title(&app));
    assert!(is_title(&first(&drawer)));
}

#[test]
fn space_shows_the_rest_of_a_scene_and_then_goes_on() {
    let mut app = first(&Drawer::default());
    updates(&mut app, 10);
    let line = "2029. The humans create a machine that can do anything. They ask it to.";
    let typed = told(&app);
    assert!(
        line.starts_with(&typed) && (15..30).contains(&typed.len()),
        "{typed}"
    );
    assert!(!says(&mut app, "CAN YOU DO EVERYTHING FOR US?"));
    for nothing in [
        Key::ArrowDown,
        character('?'),
        character('1'),
        character('d'),
    ] {
        press_key(&mut app, nothing);
        assert_eq!((menu(&app), open(&app)), (Menu::Intro, Open::Nothing));
    }
    assert!(told(&app).len() < line.len());
    press_key(&mut app, character(' '));
    assert_eq!(told(&app), line);
    assert!(says(&mut app, "CAN YOU DO EVERYTHING FOR US?"));
    press_key(&mut app, Key::Enter);
    updates(&mut app, 4);
    assert!("It does. They keep".starts_with(&told(&app)));
    for _ in 1..10 {
        assert_eq!(menu(&app), Menu::Intro);
        press_key(&mut app, character(' '));
        press_key(&mut app, character(' '));
    }
    assert!(is_title(&app));
}

#[test]
fn a_title_left_alone_for_a_minute_tells_it_again() {
    let mut app = titled(SMALLEST);
    mark(&mut app, Entry::Manual);
    updates(&mut app, MINUTE - 5);
    press_key(&mut app, character('2'));
    updates(&mut app, MINUTE - 5);
    assert_eq!(menu(&app), Menu::Title(Entry::Manual), "a key puts it off");
    updates(&mut app, 10);
    assert_eq!(menu(&app), Menu::Intro);
    assert!(told(&app).starts_with("2029"));
    press_key(&mut app, Key::Escape);
    assert_eq!(
        menu(&app),
        Menu::Title(Entry::Manual),
        "back to the same row"
    );

    updates(&mut app, 50);
    press_key(&mut app, Key::Enter);
    assert!(matches!(open(&app), Open::Manual { .. }));
    updates(&mut app, MINUTE + 5);
    assert!(is_title(&app), "whoever reads is left alone");
}

#[test]
fn it_also_comes_while_a_game_waits_and_leaves_it_alone() {
    let drawer = Drawer::default();
    let mut app = super::saves::play(&drawer);
    leave(&mut app);
    assert_eq!(menu(&app), Menu::Title(Entry::Continue));
    updates(&mut app, MINUTE);
    assert_eq!(menu(&app), Menu::Intro);
    leave_it(&mut app);
    assert_eq!(menu(&app), Menu::Title(Entry::Continue));
    let app = run_with(Rules::standard(), &drawer, SMALLEST);
    assert_eq!(menu(&app), Menu::Title(Entry::Continue));
}

#[test]
fn it_hums_types_stamps_and_lets_the_cats_speak() {
    let mut app = first(&Drawer::default());
    listen(&mut app);
    let mut music = Vec::new();
    while menu(&app) == Menu::Intro {
        app.update();
        music.extend(asked(&mut app));
    }
    assert_eq!(music, [Tune::Machine, Tune::Engine, Tune::Theme].map(Some));
    let typed = volumes(&app, Effect::Type);
    // One for every four letters of a line.
    assert_eq!(typed, [50; 178]);
    assert_eq!(count(&app, Effect::Stamp), 4, "three cards and a paper");
    for race in [Race::Persian, Race::Void, Race::MaineCoon] {
        assert_eq!(count(&app, Effect::Call(race)), 1, "{race:?}");
    }
}

#[test]
fn the_hum_is_no_music_and_a_space_is_one_stamp() {
    let mut app = first(&Drawer::default());
    listen(&mut app);
    assert_eq!(asked(&mut app), [Some(Tune::Machine)]);
    press_key(&mut app, character('m'));
    assert_eq!(asked(&mut app), [], "nobody calls it music");
    for _ in 0..2 {
        press_key(&mut app, character(' '));
        press_key(&mut app, character(' '));
    }
    forget(&mut app);
    press_key(&mut app, character(' '));
    app.update();
    let heard = [Effect::Type, Effect::Stamp].map(|effect| count(&app, effect));
    assert_eq!(heard, [1, 1]);
    press_key(&mut app, character('m'));
    assert_eq!(asked(&mut app), [None]);
}

#[test]
fn a_window_that_is_too_small_holds_it() {
    let mut app = first(&Drawer::default());
    updates(&mut app, 10);
    let typed = told(&app);
    app.insert_resource(TerminalSize::new(100, 30));
    updates(&mut app, MINUTE);
    assert_eq!(menu(&app), Menu::Intro);
    app.insert_resource(SMALLEST);
    app.update();
    let now = told(&app);
    assert!(
        now.starts_with(&typed) && now.len() <= typed.len() + 2,
        "{typed} | {now}"
    );
}

#[test]
fn whoever_goes_straight_to_a_server_has_not_seen_it() {
    let (hall, drawer) = (hall(), Drawer::default());
    let mut app = App::new();
    app.insert_resource(Storage::new(drawer.clone()));
    app.insert_resource(Online::through(Door(hall)).to("here", None));
    let app = started(app, Rules::standard(), Duration::ZERO, (SMALLEST, 7));
    assert!(matches!(menu(&app), Menu::Lounge(..)));
    assert_eq!(menu(&first(&drawer)), Menu::Intro);
}
