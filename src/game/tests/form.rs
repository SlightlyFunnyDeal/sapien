//! The box on the title that leads to games on servers, and the way back to one that was
//! left.

use super::ending::bottom_line;
use super::intro::leave_it;
use super::online::{Door, ME, begin, code, hall, pass};
use super::saves::{Drawer, game};
use super::title::{has_rows, mark};
use super::*;
use crate::game::entries::Entries;
use crate::game::letters::{Alphabet, wrapped};
use crate::game::menu::{Entry, entries};
use crate::game::online::form::Field;
use crate::game::online::{Online, Opener};
use crate::game::{Item, Shelf, Storage};
use crate::host::hall::Hall;
use crate::host::{Denial, Line, News, ServerMsg};
use crate::sim::Mode;
use bevy_ecs::prelude::With;
use bevy_transform::components::Transform;

/// A run of the program that keeps things in `drawer` and has a way into `hall`, on its
/// title.
pub(super) fn run(hall: &Hall, drawer: &Drawer, size: TerminalSize) -> App {
    let mut app = App::new();
    app.insert_resource(Storage::new(drawer.clone()));
    app.insert_resource(Online::through(Door(hall.clone())));
    let mut app = started(app, Rules::standard(), Duration::ZERO, (size, 7));
    leave_it(&mut app);
    updates(&mut app, 50);
    app
}

/// The same with the box open.
pub(super) fn boxed(hall: &Hall, drawer: &Drawer) -> App {
    let mut app = run(hall, drawer, SMALLEST);
    mark(&mut app, Entry::Online);
    press_key(&mut app, Key::Enter);
    app
}

fn write(app: &mut App, text: &str) {
    for letter in text.chars() {
        press_key(app, character(letter));
    }
    app.update();
}

/// Goes to a row of the box.
pub(super) fn go(app: &mut App, field: Field) {
    while open(app) != Open::Online(field) {
        press_key(app, Key::ArrowDown);
    }
    app.update();
}

#[test]
fn the_title_leads_to_servers_only_where_there_is_a_way() {
    let (hall, drawer) = (hall(), Drawer::default());
    let app = run(&hall, &drawer, SMALLEST);
    assert_eq!(menu(&app), Menu::Title(Entry::Start));
    has_rows(&app, &entries(false, true));
    let mut app = title_app(Rules::standard(), Duration::ZERO, SMALLEST, 7);
    updates(&mut app, 50);
    assert!(!says(&mut app, "ONLINE"));
}

#[test]
fn all_six_rows_of_the_title_fit() {
    for size in [SMALLEST, LARGE, TerminalSize::new(200, 50), window(40)] {
        let mut app = run(&hall(), &Drawer::default(), size);
        launch(&mut app);
        land(&mut app);
        leave(&mut app);
        assert_eq!(menu(&app), Menu::Title(Entry::Continue));
        let layout = screen(&app);
        if !layout.is_large() {
            has_rows(&app, &entries(true, true));
            continue;
        }
        let world = app.world_mut();
        let mut rows = world.query_filtered::<(&PixelBlock, &Transform), With<Entries>>();
        let (sprite, at) = rows.single(app.world()).unwrap();
        let at = covered(&layout, sprite, at);
        let parade_end = 2 * (crate::game::title::under_parade(&layout) - layout.world.y);
        assert!(at.y >= parade_end, "{size:?}: {at:?} under {parade_end}");
        let bottom = usize::from(at.y) + sprite.rows.len();
        assert!(bottom <= layout.pixels().1, "{size:?}: {bottom}");
    }
}

#[test]
fn the_box_has_a_row_for_everything_it_takes() {
    let mut app = boxed(&hall(), &Drawer::default());
    write(&mut app, "ann");
    insta::assert_snapshot!(composed_frame(&app));
}

#[test]
fn in_a_row_that_is_typed_every_letter_is_text() {
    let mut app = boxed(&hall(), &Drawer::default());
    assert_eq!(open(&app), Open::Online(Field::Name));
    write(&mut app, "wasd-m?! 9");
    assert_eq!(open(&app), Open::Online(Field::Server), "Space goes on");
    assert!(
        says(&mut app, "NAME         WASD-M"),
        "{}",
        composed_frame(&app)
    );
    assert_eq!(sound(&app), Sound::On);
    write(&mut app, "wDen.Lan:22 ");
    assert!(says(&mut app, "SERVER       9WDEN.LAN:22"));
    assert_eq!(open(&app), Open::Online(Field::Create));
    // Where nothing is typed they do what they do in every menu.
    write(&mut app, "m");
    assert_eq!(sound(&app), Sound::NoMusic);
    write(&mut app, "s");
    assert_eq!(open(&app), Open::Online(Field::Join));
    write(&mut app, "s1kmrtx");
    assert!(
        says(&mut app, "JOIN         SKMR_"),
        "a code has four letters"
    );
    press_key(&mut app, Key::ArrowUp);
    press_key(&mut app, Key::ArrowUp);
    app.update();
    assert!(says(&mut app, "SERVER       9WDEN.LAN:22_"));
    go(&mut app, Field::Name);
    write(&mut app, "xyz");
    assert!(
        says(&mut app, "NAME         WASD-MXY_"),
        "eight at the most"
    );
}

#[test]
fn only_what_writes_or_erases_goes_on_while_it_is_held() {
    let mut app = boxed(&hall(), &Drawer::default());
    write_key(&mut app, character('a'));
    write_repeat(&mut app, character('a'));
    app.update();
    write_release(&mut app, character('a'));
    app.update();
    assert!(
        says(&mut app, "NAME         AA_"),
        "{}",
        composed_frame(&app)
    );
    write_key(&mut app, Key::ArrowDown);
    updates(&mut app, 10);
    for _ in 0..3 {
        write_repeat(&mut app, Key::ArrowDown);
    }
    write_release(&mut app, Key::ArrowDown);
    app.update();
    assert_eq!(open(&app), Open::Online(Field::Server));
    press_key(&mut app, Key::ArrowUp);
    write(&mut app, "bcd");
    write_key(&mut app, Key::Backspace);
    write_repeat(&mut app, Key::Backspace);
    app.update();
    write_release(&mut app, Key::Backspace);
    updates(&mut app, 2);
    assert!(says(&mut app, "NAME         AAB_"));
    for _ in 0..5 {
        press_key(&mut app, Key::Backspace);
    }
    app.update();
    assert!(says(&mut app, "NAME         _"));
}

#[test]
fn a_text_longer_than_its_room_shows_its_end() {
    let mut app = boxed(&hall(), &Drawer::default());
    go(&mut app, Field::Server);
    write(&mut app, "the.first.of.the.very.many.");
    write(&mut app, "long.names.of.games.example.org");
    let shown = "SERVER       F.THE.VERY.MANY.LONG.NAMES.OF.GAMES.EXAMPLE.ORG_";
    assert!(says(&mut app, shown), "{}", composed_frame(&app));
    go(&mut app, Field::Create);
    let shown = "SERVER       OF.THE.VERY.MANY.LONG.NAMES.OF.GAMES.EXAMPLE.ORG ";
    assert!(says(&mut app, shown), "{}", composed_frame(&app));
}

#[test]
fn a_whole_ipv6_address_is_shown_and_kept() {
    let drawer = Drawer::default();
    let mut app = boxed(&hall(), &drawer);
    go(&mut app, Field::Server);
    write(&mut app, "[2a02:8070:d186:6fa0:4d3c:34bb:ccf7:fddd]:65535");
    let shown = "SERVER       [2A02:8070:D186:6FA0:4D3C:34BB:CCF7:FDDD]:65535_";
    assert!(says(&mut app, shown), "{}", composed_frame(&app));
    press_key(&mut app, Key::Escape);

    // In a large window it is in the thin letters, and only the longest by its end.
    let mut app = run(&hall(), &drawer, LARGE);
    mark(&mut app, Entry::Online);
    press_key(&mut app, Key::Enter);
    let is_drawn = |app: &mut App, text: &str| {
        app.update();
        let (rows, _) = super::title::boxed(app);
        has(&rows, Alphabet::Print.rows(text), 'B', 'I')
    };
    go(&mut app, Field::Server);
    let end = "2:8070:D186:6FA0:4D3C:34BB:CCF7:FDDD]:65535_";
    assert!(is_drawn(&mut app, end));
    for _ in 0..3 {
        press_key(&mut app, Key::Backspace);
    }
    let whole = "[2A02:8070:D186:6FA0:4D3C:34BB:CCF7:FDDD]:65_";
    assert!(is_drawn(&mut app, whole));
    go(&mut app, Field::Name);
    write(&mut app, "ann");
    let (rows, _) = super::title::boxed(&mut app);
    assert!(contains(&rows, "ANN_", 'B', 'I'), "in the heavy ones");
}

#[test]
fn what_can_not_be_had_is_said_until_the_next_key() {
    /// A way that leads nowhere.
    #[derive(Debug)]
    struct Shut;
    impl Opener for Shut {
        fn open(&self, server: &str) -> Result<Box<dyn Line>, String> {
            Err(format!("It is no server: {server}."))
        }
    }
    let mut app = boxed(&hall(), &Drawer::default());
    go(&mut app, Field::Join);
    write(&mut app, "KMA ");
    assert_eq!(open(&app), Open::Online(Field::Join));
    let line = bottom_line(&app);
    assert!(line.contains("a code is four letters"), "{line}");
    press_key(&mut app, Key::Backspace);
    app.update();
    let line = bottom_line(&app);
    assert!(line.contains("The code of a game there"), "{line}");

    app.insert_resource(Online::through(Shut));
    for field in [Field::Create, Field::Join] {
        go(&mut app, field);
        if field == Field::Join {
            write(&mut app, "KMRT");
        }
        press_key(&mut app, Key::Enter);
        app.update();
        assert_eq!(open(&app), Open::Online(Field::Server));
        assert!(is_title(&app));
        let line = bottom_line(&app);
        assert!(line.contains("It is no server:"), "{line}");
    }
    press_key(&mut app, Key::Escape);
    assert_eq!(open(&app), Open::Nothing);
    assert_eq!(menu(&app), Menu::Title(Entry::Online));
}

/// Fills the box in and asks for a game by this row.
pub(super) fn ask(app: &mut App, hall: &Hall, field: Field) {
    go(app, Field::Name);
    write(app, "ann");
    go(app, Field::Server);
    write(app, "den.lan");
    go(app, field);
    press_key(app, Key::Enter);
    pass(app, hall, 3);
}

/// Who is in the room, as the server has it.
fn names(app: &App) -> Vec<String> {
    let online = app.world().resource::<Online>();
    let room = online.room().expect("there is one to wait in");
    room.people.iter().map(|it| it.name.to_string()).collect()
}

#[test]
fn a_game_is_made_and_left_and_joined_by_its_code() {
    let (hall, drawer) = (hall(), Drawer::default());
    let mut app = boxed(&hall, &drawer);
    ask(&mut app, &hall, Field::Create);
    assert!(!is_title(&app));
    assert_eq!(open(&app), Open::Nothing);
    assert_eq!(names(&app), ["ANN"]);
    press_key(&mut app, Key::Escape);
    app.update();
    assert_eq!(open(&app), Open::Online(Field::Join));
    let typed = format!("JOIN         {}_", code());
    assert!(says(&mut app, &typed), "the code it had");
    assert!(bottom_line(&app).contains("The code of a game there"));
    press_key(&mut app, Key::Enter);
    pass(&mut app, &hall, 3);
    assert_eq!(names(&app), ["ANN"], "back in the same room");

    // The next run knows all of it, and that no game was left, as none has begun.
    let mut app = run(&hall, &drawer, SMALLEST);
    assert_eq!(menu(&app), Menu::Title(Entry::Start));
    mark(&mut app, Entry::Online);
    press_key(&mut app, Key::Enter);
    app.update();
    assert_eq!(open(&app), Open::Online(Field::Create));
    let code = format!("JOIN         {}", code());
    for text in ["NAME         ANN", "SERVER       DEN.LAN", &code] {
        assert!(says(&mut app, text), "{text} in {}", composed_frame(&app));
    }
}

/// An app in a game on a server, which has begun.
pub(super) fn playing(hall: &Hall, drawer: &Drawer) -> App {
    let mut app = boxed(hall, drawer);
    ask(&mut app, hall, Field::Create);
    begin(&mut app);
    pass(&mut app, hall, 3);
    assert!(game(&app).is_far());
    app
}

const LEFT: &str = "You left a game. A bot minds your chair on den.lan.";

#[test]
fn a_game_that_was_left_is_one_key_away_also_in_the_next_run() {
    let (hall, drawer) = (hall(), Drawer::default());
    let mut app = playing(&hall, &drawer);
    pass(&mut app, &hall, 20);
    // The program is killed in one run and leaves the game in the other.
    let killed = run(&hall, &drawer, SMALLEST);
    leave(&mut app);
    for mut app in [app, killed] {
        assert_eq!(menu(&app), Menu::Title(Entry::Online));
        assert!(bottom_line(&app).contains(LEFT), "{}", bottom_line(&app));
        press_key(&mut app, Key::Enter);
        app.update();
        assert_eq!(open(&app), Open::Online(Field::Join));
        press_key(&mut app, Key::Enter);
        pass(&mut app, &hall, 4);
        assert_eq!(menu(&app), Menu::Playing);
        assert!(view(&app).people[0], "in their own chair");
        assert!(view(&app).tick > 20, "the same game");
    }
}

#[test]
fn the_server_of_a_game_that_was_left_is_named_by_its_whole_address() {
    let server = "[2a02:8070:d186:6fa0:4d3c:34bb:ccf7:fddd]:65535";
    let text = format!(r#"(left: Some((server: "{server}", code: "KMRT")))"#);
    let mut drawer = Drawer::default();
    Shelf::write(&mut drawer, Item::Online, text.as_bytes());
    let line = bottom_line(&run(&hall(), &drawer, SMALLEST));
    assert!(line.contains(&format!("chair on {server}.")), "{line}");
}

#[test]
fn what_is_typed_over_a_game_that_was_left_does_not_lose_it() {
    let (hall, drawer) = (hall(), Drawer::default());
    let mut app = playing(&hall, &drawer);
    leave(&mut app);
    press_key(&mut app, Key::Enter);
    press_key(&mut app, Key::Backspace);
    go(&mut app, Field::Server);
    write(&mut app, ".example");
    press_key(&mut app, Key::Escape);
    app.update();
    assert!(bottom_line(&app).contains(LEFT));
    press_key(&mut app, Key::Enter);
    app.update();
    assert!(says(&mut app, "SERVER       DEN.LAN "));
    assert!(says(&mut app, &format!("JOIN         {}_", code())));
}

#[test]
fn what_is_typed_is_kept_as_the_box_closes_or_the_program_ends() {
    for is_ending in [false, true] {
        let drawer = Drawer::default();
        let mut app = boxed(&hall(), &drawer);
        go(&mut app, Field::Server);
        write(&mut app, "den");
        let kept = || Shelf::read(&drawer, Item::Online);
        assert_eq!(kept(), None, "not at every letter");
        if is_ending {
            app.world_mut().write_message(AppExit::Success);
            app.update();
        } else {
            press_key(&mut app, Key::Escape);
        }
        let text = String::from_utf8(kept().expect("it is kept")).unwrap();
        assert!(text.contains("den"), "{text}");
    }
}

#[test]
fn a_game_that_is_over_or_unknown_is_not_offered() {
    // The server has it no longer when they come back to it.
    let (hall, drawer) = (hall(), Drawer::default());
    let mut app = playing(&hall, &drawer);
    leave(&mut app);
    press_key(&mut app, Key::Enter);
    press_key(&mut app, Key::Enter);
    hall.tell(ME, News::Said(ServerMsg::Denied(Denial::NoSuchGame)));
    updates(&mut app, 2);
    assert!(bottom_line(&app).contains("knows no game with this code"));
    press_key(&mut app, Key::Escape);
    press_key(&mut app, Key::Escape);
    app.update();
    assert!(!bottom_line(&app).contains("You left a game"));
    let app = run(&hall, &drawer, SMALLEST);
    assert_eq!(menu(&app), Menu::Title(Entry::Start));

    // Or while they play, or it is over.
    for denial in [Some(Denial::NoSuchGame), Some(Denial::Banned), None] {
        let hall = super::online::hall();
        let mut app = playing(&hall, &Drawer::default());
        // The next view that comes would not have it over.
        let mut frames = 1;
        if let Some(denial) = denial {
            hall.tell(ME, News::Said(ServerMsg::Denied(denial)));
            frames = 2;
        } else {
            let mut play = app.world_mut().resource_mut::<Play>();
            play.stage(|view| view.phase = Phase::Over);
        }
        updates(&mut app, frames);
        assert_eq!(app.world().resource::<Online>().left(), None);
    }
    // Being in it from another window is no reason to forget it.
    let hall = super::online::hall();
    let mut app = playing(&hall, &Drawer::default());
    hall.tell(ME, News::Said(ServerMsg::Denied(Denial::Elsewhere)));
    updates(&mut app, 2);
    assert!(app.world().resource::<Online>().left().is_some());
}

#[test]
fn a_solo_game_goes_on_waiting_beside_one_on_a_server() {
    let (hall, drawer) = (hall(), Drawer::default());
    let mut app = run(&hall, &drawer, SMALLEST);
    launch(&mut app);
    land(&mut app);
    leave(&mut app);
    mark(&mut app, Entry::Online);
    press_key(&mut app, Key::Enter);
    ask(&mut app, &hall, Field::Create);
    begin(&mut app);
    pass(&mut app, &hall, 3);
    leave(&mut app);
    assert_eq!(menu(&app), Menu::Title(Entry::Online));
    has_all(&mut app);
    mark(&mut app, Entry::Continue);
    press_key(&mut app, Key::Enter);
    assert_eq!(menu(&app), Menu::Playing);
    assert!(!game(&app).is_far());
}

fn has_all(app: &mut App) {
    for entry in entries(true, true) {
        assert!(says(app, entry.name()), "{entry:?}");
    }
}

#[test]
fn a_file_that_makes_no_sense_is_one_that_is_not_there() {
    for text in [
        "nonsense",
        "(name: \"far too long a name\")",
        "(server: \"\\u{1b}[2J den.lan\", code: \"k\\u{7}M\")",
    ] {
        let mut drawer = Drawer::default();
        Shelf::write(&mut drawer, Item::Online, text.as_bytes());
        let mut app = run(&hall(), &drawer, SMALLEST);
        assert_eq!(menu(&app), Menu::Title(Entry::Start));
        mark(&mut app, Entry::Online);
        press_key(&mut app, Key::Enter);
        app.update();
        assert!(says(&mut app, "NAME "), "{text}");
        assert_eq!(
            says(&mut app, "SERVER       [2JDEN.LAN "),
            text.contains("den")
        );
    }
}

#[test]
fn every_line_about_the_box_fits_a_large_window() {
    let app = boxed(&hall(), &Drawer::default());
    let online = app.world().resource::<Online>();
    let fields = [
        Field::Name,
        Field::Server,
        Field::Create,
        Field::Join,
        Field::Strangers,
    ];
    let long = crate::game::menu::left("[2a02:8070:d186:6fa0:4d3c:34bb:ccf7:fddd]:2222");
    for line in fields
        .map(|field| online.about(field, Mode::Standard))
        .into_iter()
        .chain([online.about(Field::Strangers, Mode::Campaign), &*long])
    {
        let rows = wrapped(line, 288);
        assert!(matches!(rows.len(), 1 | 2), "{line}");
        assert!(rows.iter().all(|row| letters::width(row) <= 288), "{line}");
    }
}
