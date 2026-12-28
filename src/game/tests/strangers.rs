//! A game with strangers: the way to one from the box, the room with a clock in it, and
//! where it leads once it is over.

use super::ending::bottom_line;
use super::form::{ask, boxed, go, run};
use super::lounge::{picture, room};
use super::online::{FRIEND, ME, OPENING, code, comes, go_to, goes_on, hello, pass, short};
use super::saves::{Drawer, game};
use super::title::mark;
use super::*;
use crate::game::lounge::{Line, Picture};
use crate::game::menu::Entry;
use crate::game::online::form::Field;
use crate::game::online::{Online, wait_for};
use crate::game::settings::Settings;
use crate::host::hall::Hall;
use crate::host::{Choice, Denial, Far, Hello, Name, News, Room, ServerMsg};
use crate::sim::{Mode, Opening};

/// A hall for strangers, in which a game has one round.
fn hall() -> Hall {
    Hall::new(Room::new(code(), OPENING, short(), 5).among_strangers())
}

/// Asks for strangers in the box.
fn asked(hall: &Hall, drawer: &Drawer) -> App {
    let mut app = boxed(hall, drawer);
    ask(&mut app, hall, Field::Strangers);
    app
}

/// Somebody else who wants to play with strangers.
fn stranger(hall: &Hall) -> Far {
    let is_open = true;
    comes(
        hall,
        FRIEND,
        Hello {
            is_open,
            ..hello(Suit::Blue, "EVE")
        },
    )
}

/// The game of the player and a stranger, which has just begun as both are ready.
fn begun(hall: &Hall, drawer: &Drawer) -> (App, Far) {
    let mut app = asked(hall, drawer);
    let mut other = stranger(hall);
    pass(&mut app, hall, 3);
    other.choose(Choice::Ready, false);
    go_to(&mut app, Line::Ready);
    press_key(&mut app, Key::Enter);
    pass(&mut app, hall, 3);
    assert_eq!(menu(&app), Menu::Playing);
    (app, other)
}

/// Plays on until the game is over, as fast as both press Space.
fn finish(app: &mut App, hall: &Hall, other: &mut Far) {
    while hall.kept().is_empty() {
        press_key(app, character(' '));
        goes_on(app, hall, other);
    }
    pass(app, hall, 3);
}

/// What stands over the cushions.
fn heading(app: &mut App) -> Vec<String> {
    picture(app, Picture::Code).unwrap().0.rows
}

fn heading_of(text: &str) -> Vec<String> {
    letters::enlarged(&letters::rows(text), 2)
}

#[test]
fn the_box_leads_to_a_room_with_a_clock_in_place_of_a_code() {
    let (hall, drawer) = (hall(), Drawer::default());
    let mut app = boxed(&hall, &drawer);
    go(&mut app, Field::Strangers);
    let line = bottom_line(&app);
    assert!(line.contains("whoever else wants one"), "{line}");
    let mut app = asked(&hall, &drawer);
    assert_eq!(room(&app).clock, Some(45));
    assert_eq!(heading(&mut app), heading_of("0:45"));
    let line = bottom_line(&app);
    assert!(line.contains("Nobody else so far."), "{line}");
    pass(&mut app, &hall, 40 * 20);
    assert_eq!(heading(&mut app), heading_of("0:05"));
    // Alone they can't have it begin, and there is no row for it.
    go_to(&mut app, Line::Speed);
    assert!(says(&mut app, "BOT SPEED") && !says(&mut app, "BEGIN"));
    press_key(&mut app, Key::ArrowDown);
    assert!(matches!(menu(&app), Menu::Lounge(Line::Suit, _)));
    pass(&mut app, &hall, 5 * 20 + 3);
    assert_eq!(menu(&app), Menu::Playing);
    assert_eq!(view(&app).people, [true, false, false, false]);
}

#[test]
fn in_a_large_window_the_row_and_the_clock_are_in_letters() {
    let hall = hall();
    let mut app = run(&hall, &Drawer::default(), LARGE);
    mark(&mut app, Entry::Online);
    press_key(&mut app, Key::Enter);
    go(&mut app, Field::Strangers);
    assert!(!says(&mut app, "PLAY STRANGERS"), "no text");
    let (rows, _) = super::title::boxed(&mut app);
    for (text, ink) in [
        ("> PLAY STRANGERS <", 'B'),
        ("CREATE A GAME", 'D'),
        ("JOIN", 'D'),
        ("BACK", 'D'),
    ] {
        assert!(contains(&rows, text, ink, 'I'), "{text}");
    }
    press_key(&mut app, Key::Enter);
    pass(&mut app, &hall, 3);
    let clock = letters::enlarged(&letters::rows("0:45"), 4);
    assert_eq!(heading(&mut app), clock);
}

#[test]
fn the_way_back_from_that_room_is_the_row_it_came_from_and_no_code_is_kept() {
    let (hall, drawer) = (hall(), Drawer::default());
    let mut app = asked(&hall, &drawer);
    press_key(&mut app, Key::Escape);
    app.update();
    assert_eq!(menu(&app), Menu::Title(Entry::Online));
    assert_eq!(open(&app), Open::Online(Field::Strangers));
    assert!(says(&mut app, "JOIN  ") && !says(&mut app, &code().to_string()));
}

#[test]
fn strangers_go_by_their_suits_and_begin_once_both_are_ready() {
    let (hall, drawer) = (hall(), Drawer::default());
    let mut app = asked(&hall, &drawer);
    let mut other = stranger(&hall);
    pass(&mut app, &hall, 3);
    let suits: Vec<_> = room(&app).people.iter().map(|it| it.cat.suit).collect();
    let line = bottom_line(&app);
    let both = format!(
        "{} and you are not ready. It begins once all are",
        suits[1].name()
    );
    assert!(line.contains(&both), "{line}");
    assert!(!says(&mut app, "EVE") && !says(&mut app, "ANN"));
    other.choose(Choice::Ready, false);
    pass(&mut app, &hall, 3);
    assert!(bottom_line(&app).contains("You are not ready."));
    go_to(&mut app, Line::Ready);
    press_key(&mut app, Key::Enter);
    pass(&mut app, &hall, 3);
    assert_eq!(menu(&app), Menu::Playing);
    assert_eq!(view(&app).people, [true, true, false, false]);
    assert_eq!(game(&app).names(), [Name::NONE; 4]);
    // The code would lead nobody there, so it is not told.
    press_key(&mut app, Key::Escape);
    app.update();
    let line = bottom_line(&app);
    assert!(line.contains("goes on without you"), "{line}");
    assert!(!line.contains("code"), "{line}");
}

#[test]
fn after_the_standings_space_leads_to_more_strangers_and_esc_to_the_title() {
    for (key, opens) in [
        (character(' '), Open::Online(Field::Strangers)),
        (Key::Escape, Open::Nothing),
    ] {
        let (hall, drawer) = (hall(), Drawer::default());
        let (mut app, mut other) = begun(&hall, &drawer);
        finish(&mut app, &hall, &mut other);
        assert_eq!(menu(&app), Menu::Playing);
        assert_eq!(view(&app).phase, Phase::Over);
        // The first Space only ends the humans' moment.
        press_key(&mut app, character(' '));
        press_key(&mut app, key);
        app.update();
        assert!(is_title(&app));
        assert_eq!(open(&app), opens);
        assert!(!game(&app).is_far());
        let online = app.world().resource::<Online>();
        assert!(online.left().is_none() && online.room().is_none());
        pass(&mut app, &hall, 5);
        assert!(is_title(&app), "nothing brings them back");
    }
}

#[test]
fn whoever_is_shut_out_of_the_game_is_not_led_to_another() {
    let (hall, drawer) = (hall(), Drawer::default());
    let (mut app, _other) = begun(&hall, &drawer);
    hall.tell(ME, News::Said(ServerMsg::Denied(Denial::Elsewhere)));
    pass(&mut app, &hall, 2);
    press_key(&mut app, character(' '));
    assert!(is_title(&app) && open(&app) == Open::Nothing);
}

#[test]
fn a_game_that_was_left_is_joined_again_by_the_code_nobody_else_can_use() {
    let (hall, drawer) = (hall(), Drawer::default());
    let (mut app, mut other) = begun(&hall, &drawer);
    pass(&mut app, &hall, 20);
    leave(&mut app);
    assert_eq!(menu(&app), Menu::Title(Entry::Online));
    for app in [&mut app, &mut run(&hall, &drawer, SMALLEST)] {
        mark(app, Entry::Online);
        press_key(app, Key::Enter);
        app.update();
        assert_eq!(open(app), Open::Online(Field::Join));
        assert!(says(app, &format!("JOIN         {}_", code())));
        press_key(app, Key::Enter);
        pass(app, &hall, 4);
        assert_eq!(menu(app), Menu::Playing);
        assert!(view(app).people[0], "in their own chair");
        assert!(game(app).is_open());
    }

    // It ends while the line is cut, and then there is nothing to come back to.
    let mut app = run(&hall, &drawer, SMALLEST);
    press_key(&mut app, Key::Enter);
    press_key(&mut app, Key::Enter);
    pass(&mut app, &hall, 4);
    hall.cut(ME, true);
    super::again::finish(&hall, &mut other);
    hall.cut(ME, false);
    pass(&mut app, &hall, 4);
    assert!(bottom_line(&app).contains("The server knows no game with this code."));
    assert_eq!(app.world().resource::<Online>().left(), None);
    press_key(&mut app, Key::Escape);
    assert_eq!(menu(&app), Menu::Title(Entry::Start));
}

#[test]
fn only_the_first_has_the_rows_of_the_game_and_nobody_the_last_one() {
    let (hall, drawer) = (hall(), Drawer::default());
    let app = asked(&hall, &drawer);
    let mut waiting = room(&app);
    assert_eq!(Line::Begin.within(&waiting), Line::Speed);
    assert_eq!(Line::World.within(&waiting), Line::World);
    waiting.people = vec![waiting.people[0]; 3];
    waiting.people[0].cat.suit = Suit::Purple;
    waiting.people[1].cat.suit = Suit::Green;
    waiting.you = 2;
    assert_eq!(Line::World.within(&waiting), Line::Ready);
    let line = wait_for(&waiting);
    assert_eq!(
        line,
        "Purple, Green and you are not ready. It begins once all are, or when time is up."
    );
    assert!(letters::wrapped(&line, 288).len() <= 2, "the longest");
}

#[test]
fn a_campaign_with_strangers_is_said_to_be_one_and_stays_one() {
    let opening = Opening {
        mode: Mode::Campaign,
        ..OPENING
    };
    let hall = Hall::new(Room::new(code(), opening, short(), 5).among_strangers());
    let mut app = boxed(&hall, &Drawer::default());
    app.world_mut().resource_mut::<Settings>().mode = Mode::Campaign;
    go(&mut app, Field::Strangers);
    let line = bottom_line(&app);
    assert!(
        line.contains("A campaign with whoever else wants one."),
        "{line}"
    );
    press_key(&mut app, Key::Enter);
    pass(&mut app, &hall, 3);
    assert_eq!(room(&app).opening.mode, Mode::Campaign);
    assert!(says(&mut app, "MODE             CAMPAIGN"));
    go_to(&mut app, Line::Difficulty);
    press_key(&mut app, Key::ArrowDown);
    assert!(matches!(menu(&app), Menu::Lounge(Line::Speed, _)));
    press_key(&mut app, Key::ArrowUp);
    assert!(matches!(menu(&app), Menu::Lounge(Line::Difficulty, _)));
    // With a code the first of them can still choose another mode.
    let mut waiting = room(&app);
    assert_eq!(Line::Mode.within(&waiting), Line::Speed);
    waiting.clock = None;
    assert_eq!(Line::Mode.within(&waiting), Line::Mode);
}
