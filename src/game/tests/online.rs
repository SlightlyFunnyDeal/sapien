//! A game on a server: finding it, waiting for it to begin, and what happens when the
//! line or the chair is gone.

use super::cue::{count, listen};
use super::ending::bottom_line;
use super::saves::game;
use super::title::mark;
use super::*;
use crate::game::Effect;
use crate::game::letters::wrapped;
use crate::game::look::Look;
use crate::game::lounge::Line;
use crate::game::menu::Entry;
use crate::game::online::form::Field;
use crate::game::online::{Online, Opener};
use crate::game::settings::Settings;
use crate::host::hall::Hall;
use crate::host::{
    ClientMsg, Code, Denial, Far, Hello, Name, News, Room, ServerMsg, Tick, Update, Who,
};
use crate::sim::{Difficulty, Mode, Opening, Race};

pub(super) const OPENING: Opening = Opening {
    world: WorldId::Desert,
    difficulty: Difficulty::Standard,
    mode: Mode::Quick,
};
/// The number the player goes by, and a friend's.
pub(super) const ME: u8 = 1;
pub(super) const FRIEND: u8 = 2;

pub(super) fn code() -> Code {
    Code::nth(7)
}

pub(super) fn hall() -> Hall {
    ruled(Rules::standard())
}

/// A hall for a game by these rules.
pub(super) fn ruled(rules: Rules) -> Hall {
    Hall::new(Room::new(code(), OPENING, rules, 5))
}

/// Rules by which a game has one round.
pub(super) fn short() -> Rules {
    let mut rules = Rules::standard();
    rules.modes.quick.rounds = 1;
    rules
}

/// Lets frames pass, and as much time in the hall.
pub(super) fn pass(app: &mut App, hall: &Hall, frames: usize) {
    for _ in 0..frames {
        app.update();
        hall.tick();
    }
}

/// The way into a hall, whichever server is asked for.
#[derive(Debug)]
pub(super) struct Door(pub Hall);

impl Opener for Door {
    fn open(&self, _: &str) -> Result<Box<dyn crate::host::Line>, String> {
        Ok(Box::new(self.0.line(ME)))
    }
}

/// An app that was started to join the game in `hall`.
pub(super) fn app_for(hall: &Hall, code: Option<Code>, size: TerminalSize) -> App {
    let mut app = App::new();
    app.insert_resource(Online::through(Door(hall.clone())).to("den.lan", code));
    started(app, Rules::standard(), Duration::ZERO, (size, 7))
}

/// The same once the server has heard of it.
pub(super) fn asked(hall: &Hall, code: Option<Code>) -> App {
    let mut app = app_for(hall, code, SMALLEST);
    pass(&mut app, hall, 3);
    app
}

/// A game that has begun, with this player alone in it.
fn begun(hall: &Hall) -> App {
    let mut app = asked(hall, None);
    begin(&mut app);
    pass(&mut app, hall, 3);
    assert_eq!(menu(&app), Menu::Playing);
    app
}

/// Marks a row of the room.
pub(super) fn go_to(app: &mut App, line: Line) {
    while !matches!(menu(app), Menu::Lounge(at, _) if at == line) {
        press_key(app, Key::ArrowDown);
    }
}

/// Has the game begin.
pub(super) fn begin(app: &mut App) {
    go_to(app, Line::Begin);
    press_key(app, Key::Enter);
}

pub(super) fn friend(hall: &Hall, who: u8, suit: Suit) -> Far {
    named(hall, who, suit, "")
}

/// Somebody else in the game, who goes by a name.
pub(super) fn named(hall: &Hall, who: u8, suit: Suit, name: &str) -> Far {
    let code = Some(code());
    comes(
        hall,
        who,
        Hello {
            code,
            ..hello(suit, name)
        },
    )
}

/// What somebody says who wants a game of their own.
pub(super) fn hello(suit: Suit, name: &str) -> Hello {
    let race = Race::Void;
    Hello {
        code: None,
        is_open: false,
        name: name.parse().unwrap(),
        cat: Cat { race, suit },
        opening: OPENING,
        is_quick: false,
    }
}

/// Somebody else who comes to the hall and says this.
pub(super) fn comes(hall: &Hall, who: u8, hello: Hello) -> Far {
    let mut far = Far::join(Box::new(hall.line(who)), hello);
    far.pass(TICK);
    hall.tick();
    far
}

/// The room with a friend in it, who goes by `name` and has another race.
pub(super) fn with_friend(hall: &Hall, size: TerminalSize, name: &str) -> (App, Far) {
    let mut app = app_for(hall, None, size);
    listen(&mut app);
    pass(&mut app, hall, 3);
    let friend = named(hall, FRIEND, Suit::Blue, name);
    pass(&mut app, hall, 3);
    (app, friend)
}

/// The game the two of them play, which has just begun.
pub(super) fn at_table(hall: &Hall, size: TerminalSize, name: &str) -> (App, Far) {
    let (mut app, mut friend) = with_friend(hall, size, name);
    begin(&mut app);
    pass(&mut app, hall, 3);
    friend.pass(TICK);
    assert_eq!(menu(&app), Menu::Playing);
    (app, friend)
}

/// Lets a tick go by, in which a friend presses Space and sees all that has come.
pub(super) fn goes_on(app: &App, hall: &Hall, friend: &mut Far) {
    friend.say(Input::Act, view(app).tick);
    friend.pass(TICK);
    friend.next(&Rules::standard());
    hall.tick();
}

#[test]
fn a_new_game_waits_for_others_and_begins() {
    let hall = hall();
    let mut app = app_for(&hall, None, SMALLEST);
    assert_eq!(menu(&app), Menu::Lounge(Line::Suit, Cat::default()));
    assert!(bottom_line(&app).contains("scratching at the server's door"));
    pass(&mut app, &hall, 3);
    let _friend = friend(&hall, FRIEND, Suit::Blue);
    pass(&mut app, &hall, 3);
    begin(&mut app);
    pass(&mut app, &hall, 3);
    assert_eq!(menu(&app), Menu::Playing);
    let play = game(&app);
    assert!(play.is_far());
    assert_eq!(play.view().people, [true, true, false, false]);
    assert_eq!(play.view().colony.world, WorldId::Desert, "the room's");
    assert_eq!(play.rules().rounds, Rules::standard().modes.quick.rounds);
    let before = view(&app).tick;
    pass(&mut app, &hall, 20);
    assert_eq!(view(&app).tick, before + 20);
    press_key(&mut app, Key::Escape);
    let line = bottom_line(&app);
    assert!(line.contains(&format!("The code is {}.", code())), "{line}");
}

#[test]
fn whoever_joins_gets_another_suit_if_theirs_is_taken_and_can_not_begin() {
    let hall = hall();
    let mut first = friend(&hall, FRIEND, Suit::Red);
    let mut app = asked(&hall, Some(code()));
    let blue = Cat {
        suit: Suit::Blue,
        ..Cat::default()
    };
    assert_eq!(menu(&app), Menu::Lounge(Line::Suit, blue));
    for _ in Suit::ALL {
        press_key(&mut app, Key::ArrowUp);
        assert!(!matches!(menu(&app), Menu::Lounge(Line::Begin, _)));
    }
    pass(&mut app, &hall, 5);
    assert!(matches!(menu(&app), Menu::Lounge(..)));
    first.start();
    pass(&mut app, &hall, 3);
    assert_eq!(menu(&app), Menu::Playing);
    assert_eq!(game(&app).cat(SEAT).suit, Suit::Blue);
}

#[test]
fn a_lost_line_holds_the_picture_until_it_is_back() {
    let hall = hall();
    let mut app = begun(&hall);
    // Somebody else is there, so the game goes on without them.
    let _friend = friend(&hall, FRIEND, Suit::Blue);
    pass(&mut app, &hall, 10);
    hall.cut(ME, true);
    pass(&mut app, &hall, 2);
    let held = view(&app);
    assert!(bottom_line(&app).contains("The line is lost. Trying again."));
    pass(&mut app, &hall, 30);
    assert_eq!(view(&app), held);
    hall.cut(ME, false);
    pass(&mut app, &hall, 3);
    assert!(view(&app).tick > held.tick + 25);
    assert!(!bottom_line(&app).contains("The line is lost"));
}

#[test]
fn a_key_gets_the_chair_back_from_a_bot_and_does_nothing_else() {
    let hall = hall();
    let mut app = begun(&hall);
    let mut other = friend(&hall, FRIEND, Suit::Blue);
    let is_out = |app: &App| !view(app).people[0];
    for _ in 0..40_000 {
        // The friend goes on from every table, and this player does nothing at all.
        other.pass(TICK);
        for update in other.next(&Rules::standard()) {
            if matches!(update.view.phase, Phase::Standings { .. }) {
                other.say(Input::Act, update.view.tick);
            }
        }
        pass(&mut app, &hall, 1);
        if is_out(&app) {
            break;
        }
    }
    assert!(is_out(&app), "a bot has the seat after two turns");
    let line = bottom_line(&app);
    assert!(line.contains("A bot has your chair."), "{line}");
    write_key(&mut app, Key::ArrowLeft);
    app.update();
    let held = app.world().resource::<HeldWalkKeys>();
    assert_eq!(held.direction(), None, "it is down, and walks nobody");
    let look = app.world().resource::<Look>();
    assert_eq!(look.plot(), None, "nor does it look round the map");
    pass(&mut app, &hall, 4);
    assert!(!is_out(&app));
    let line = bottom_line(&app);
    assert!(!line.contains("A bot has your chair."), "{line}");
    assert!(!line.contains("The bot has been thanked."), "{line}");
}

/// Closes the box they came back to, and starts a game that is not on a server.
fn play_here(app: &mut App) {
    assert_eq!(open(app), Open::Online(Field::Join));
    press_key(app, Key::Escape);
    updates(app, 200);
    mark(app, Entry::Start);
    launch(app);
}

#[test]
fn esc_goes_back_to_the_title_and_the_next_game_is_here() {
    let hall = hall();
    for has_asked in [false, true] {
        let mut app = if has_asked {
            asked(&hall, None)
        } else {
            app_for(&hall, None, SMALLEST)
        };
        press_key(&mut app, Key::Escape);
        pass(&mut app, &hall, 5);
        assert!(is_title(&app), "nothing brings them back");
        play_here(&mut app);
        assert!(!game(&app).is_far());
    }
}

#[test]
fn a_no_is_said_and_leads_back_to_the_title_and_to_games_here() {
    let hall = hall();
    let others = (3..7).zip(Suit::ALL);
    let others: Vec<_> = others.map(|(who, suit)| friend(&hall, who, suit)).collect();
    assert_eq!(others.len(), SEATS);
    for key in [Key::Escape, Key::Enter, character(' ')] {
        let mut app = asked(&hall, Some(code()));
        assert!(bottom_line(&app).contains("People have all the chairs"));
        press_key(&mut app, key);
        assert!(is_title(&app));
        play_here(&mut app);
        assert_eq!(menu(&app), Menu::Playing);
        assert!(!game(&app).is_far());
    }
}

#[test]
fn a_game_that_is_closed_to_them_is_left_with_one_key() {
    for key in [Key::Escape, character(' ')] {
        let hall = hall();
        let mut app = begun(&hall);
        pass(&mut app, &hall, 10);
        hall.tell(ME, News::Said(ServerMsg::Denied(Denial::Elsewhere)));
        pass(&mut app, &hall, 2);
        let line = bottom_line(&app);
        assert!(
            line.contains("This game is open in another window of yours, and goes on there."),
            "{line}"
        );
        press_key(&mut app, key);
        assert!(is_title(&app));
        assert_eq!(open(&app), Open::Nothing);
        assert!(!game(&app).is_far());
    }
}

#[test]
fn whoever_is_shut_out_while_a_bot_plays_for_them_gets_back_to_the_title() {
    for key in [Key::Escape, character(' ')] {
        let hall = hall();
        let mut app = begun(&hall);
        pass(&mut app, &hall, 5);
        let mut view = view(&app);
        view.people[0] = false;
        view.tick += 1;
        let events = Vec::new();
        let tick = Box::new(Tick {
            lag: 0,
            names: [Name::NONE; SEATS],
            update: Update {
                view,
                events,
                said: Vec::new(),
            },
        });
        hall.tell(ME, News::Said(ServerMsg::Tick(tick)));
        updates(&mut app, 100);
        assert!(bottom_line(&app).contains("A bot has your chair."));
        hall.tell(ME, News::Said(ServerMsg::Denied(Denial::NoSuchGame)));
        app.update();
        assert!(bottom_line(&app).contains("The server knows no game"));
        press_key(&mut app, key);
        assert!(is_title(&app));
    }
}

#[test]
fn every_line_about_the_server_fits_a_large_window() {
    let hall = hall();
    let mut app = app_for(&hall, None, LARGE);
    let denials = [
        Denial::NoSuchGame,
        Denial::Full,
        Denial::Elsewhere,
        Denial::Closing,
        Denial::Busy,
        Denial::Banned,
        Denial::Version("0.1.0".into()),
        Denial::Version("10.11.12\u{1b}[2J@ and much, much more than any version".into()),
    ];
    let why = "Could not \u{1b}[2J@resolve a.very.long.name.example.org\n".repeat(3);
    let news = denials.map(|denial| News::Said(ServerMsg::Denied(denial)));
    let mut lines = Vec::new();
    for news in news.into_iter().chain([News::Lost(why)]) {
        hall.tell(ME, news);
        app.update();
        lines.push(app.world().resource::<Online>().room_now().unwrap_err());
    }
    assert!(
        lines[6].contains("another build of version 0.1.0"),
        "{lines:?}"
    );
    assert!(lines[7].contains("version 10.11.12"), "{lines:?}");
    assert!(lines[8].starts_with("No line yet: Could not"), "{lines:?}");
    for line in &lines {
        assert!(wrapped(line, 288).len() <= 2, "{line}");
        assert!(!line.contains(['\u{1b}', '\n', '@']), "{line:?}");
    }
}

/// A game with a friend who goes by `name`, and what the bottom line said in it, each
/// thing once.
fn told_of(name: &str, on: impl Fn(&Phase) -> bool) -> Vec<String> {
    let hall = hall();
    let (mut app, _friend) = at_table(&hall, SMALLEST, name);
    for _ in 0..40_000 {
        if on(&view(&app).phase) {
            break;
        }
        write_key(&mut app, character(' '));
        // The friend says nothing, and is still there.
        hall.look(|room| room.hear(Who([FRIEND; 32]), &ClientMsg::At(0)));
        pass(&mut app, &hall, 1);
    }
    let mut lines = Vec::new();
    let mut watch = |app: &mut App, ticks| {
        for _ in 0..ticks {
            pass(app, &hall, 1);
            let line = bottom_line(app).trim().to_owned();
            if line.contains("table.") || line.contains("thanked") {
                lines.push(line);
            }
        }
    };
    hall.cut(FRIEND, true);
    watch(&mut app, 98);
    hall.cut(FRIEND, false);
    let _back = named(&hall, FRIEND, Suit::Blue, name);
    watch(&mut app, 10);
    hall.cut(FRIEND, true);
    watch(&mut app, 120);
    hall.cut(FRIEND, false);
    let _back = named(&hall, FRIEND, Suit::Blue, name);
    watch(&mut app, 60);
    let last = bottom_line(&app);
    assert!(!last.contains("thanked"), "it is old by now");
    lines.dedup();
    lines
}

#[test]
fn who_leaves_the_table_and_who_is_back_is_told_also_in_an_auction() {
    let is_auction = |phase: &Phase| matches!(phase, Phase::Auction(_));
    let lines = told_of("ANN", is_auction);
    let expected = [
        "ANN has left the table. A bot plays Blue.",
        "ANN plays Blue now. The bot has been thanked.",
    ];
    assert_eq!(lines, expected, "and a short gap is no news");
    let is_table = |phase: &Phase| matches!(phase, Phase::Standings { .. });
    let expected = [
        "Blue has left the table. A bot plays on.",
        "Somebody plays Blue now. The bot has been thanked.",
    ];
    assert_eq!(told_of("", is_table), expected);
}

#[test]
fn a_line_over_which_nothing_comes_for_a_second_is_slow() {
    let hall = hall();
    let mut app = begun(&hall);
    pass(&mut app, &hall, 3);
    let is_slow = |app: &App| bottom_line(app).contains("The line is slow.");
    updates(&mut app, 19);
    assert!(!is_slow(&app));
    updates(&mut app, 2);
    assert!(is_slow(&app));
    pass(&mut app, &hall, 2);
    assert!(!is_slow(&app));
}

#[test]
fn paws_are_silent_where_bots_go_twice_as_fast() {
    let paws = |is_quick| {
        let room = Room::new(code(), OPENING, Rules::standard(), 5).hurried(is_quick);
        let hall = Hall::new(room);
        let mut app = begun(&hall);
        let has_bots_turn = |app: &App| game(app).is_bots_turn();
        while !has_bots_turn(&app) {
            write_key(&mut app, character(' '));
            pass(&mut app, &hall, 1);
        }
        listen(&mut app);
        pass(&mut app, &hall, 100);
        count(&app, Effect::Step)
    };
    assert!(paws(false) > 5);
    assert_eq!(paws(true), 0);
}

#[test]
fn a_new_game_hurries_bots_if_ones_own_do() {
    let mut play = Play::new(Rules::standard(), 7, Cat::default());
    for (speed, is_quick) in [(1, false), (2, true), (4, true)] {
        play.speed = speed;
        assert_eq!(play.made(Settings::default()).1, is_quick);
    }
}
