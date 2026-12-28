//! The room where people wait for a game on a server: who lies in it, what they choose
//! and what it says of them.

use super::cue::{count, listen};
use super::ending::bottom_line;
use super::online::{FRIEND, OPENING, app_for, asked, begin, code, friend, go_to, hall, pass};
use super::*;
use crate::game::Effect;
use crate::game::layout::Layout;
use crate::game::letters::wrapped;
use crate::game::lounge::{Line, Picture};
use crate::game::manual::{Page, Topic};
use crate::game::menu::Entry;
use crate::game::online::form::Field;
use crate::game::online::{Online, wait_for};
use crate::host::hall::Hall;
use crate::host::{Choice, Code, Far, Name, Sitter, Waiting};
use crate::sim::{Difficulty, Mode, Opening, Race};
use bevy_ecs::prelude::Component;
use bevy_transform::components::Transform;
use plurimus::ratatui_core::layout::Rect;

/// The room `hall` has, as its first person sees it.
fn inside(hall: &Hall, size: TerminalSize) -> App {
    let mut app = app_for(hall, None, size);
    reports_releases(&mut app, true);
    pass(&mut app, hall, 3);
    app
}

/// The same with somebody else in it.
fn joined(hall: &Hall) -> (App, Far) {
    let app = inside(hall, SMALLEST);
    (app, friend(hall, FRIEND, Suit::Blue))
}

/// The room as this player was told of it last.
pub(super) fn room(app: &App) -> Waiting {
    let online = app.world().resource::<Online>();
    online.room().expect("they wait").clone()
}

/// A picture that is shown, and the pixels it covers.
pub(super) fn picture<P: Component + PartialEq>(
    app: &mut App,
    wanted: P,
) -> Option<(PixelBlock, Rect)> {
    let layout = screen(app);
    let mut pictures = app.world_mut().query::<(&P, &PixelBlock, &Transform)>();
    let mut pictures = pictures.iter(app.world());
    let (_, sprite, at) = pictures.find(|(picture, ..)| **picture == wanted)?;
    let is_shown = !sprite.rows.is_empty();
    is_shown.then(|| (sprite.clone(), covered(&layout, sprite, at)))
}

fn colour(sprite: &PixelBlock, letter: char) -> Color {
    let found = sprite.palette.iter().find(|(own, _)| *own == letter);
    found.unwrap_or_else(|| panic!("no {letter}")).1
}

/// Presses a key, and lets the server hear of it and the client of what came of it.
fn press(app: &mut App, hall: &Hall, key: Key) {
    press_key(app, key);
    pass(app, hall, 3);
}

#[test]
fn two_wait_and_two_cushions_are_free() {
    let hall = hall();
    let (mut app, mut friend) = joined(&hall);
    friend.choose(Choice::Ready, false);
    pass(&mut app, &hall, 3);
    insta::assert_snapshot!(composed_frame(&app));
}

#[test]
fn whoever_makes_a_game_has_a_row_for_all_of_it() {
    let hall = hall();
    let app = inside(&hall, SMALLEST);
    let frame = composed_frame(&app);
    for text in [
        "WAITING ROOM",
        "> RED <",
        "ORANGE",
        "BOT",
        "SUIT         <     RED      >",
        "RACE              ORANGE",
        "READY               NO",
        "WORLD             DESERT",
        "DIFFICULTY       STANDARD",
        "MODE              QUICK",
        "BOT SPEED           1X",
        "BEGIN",
    ] {
        assert!(frame.contains(text), "{text} in {frame}");
    }
    assert!(!frame.contains("> BEGIN <"));
}

#[test]
fn every_row_turns_what_it_says() {
    let hall = hall();
    let mut app = inside(&hall, SMALLEST);
    listen(&mut app);
    for (line, key, value) in [
        (Line::Suit, Key::ArrowLeft, "PURPLE"),
        (Line::Race, Key::ArrowRight, "SIAMESE"),
        (Line::Ready, Key::Enter, "YES"),
        (Line::World, Key::ArrowLeft, "TEMPERATE"),
        (Line::Difficulty, character(' '), "RUTHLESS"),
        (Line::Mode, Key::ArrowRight, "CAMPAIGN"),
        (Line::Speed, Key::ArrowRight, "2X"),
    ] {
        go_to(&mut app, line);
        // A race calls, and being ready has a sound of its own.
        let is_plain = !matches!(line, Line::Race | Line::Ready);
        let moves = count(&app, Effect::Move) + usize::from(is_plain);
        press(&mut app, &hall, key);
        assert!(says(&mut app, value), "{value} in {}", composed_frame(&app));
        assert_eq!(count(&app, Effect::Move), moves, "{value}");
    }
    let Waiting {
        opening,
        people,
        is_quick,
        ..
    } = room(&app);
    assert!(is_quick);
    let cat = Cat {
        race: Race::Siamese,
        suit: Suit::Purple,
    };
    assert_eq!((people[0].cat, people[0].is_ready), (cat, true));
    assert_eq!(menu(&app), Menu::Lounge(Line::Speed, cat));
    let chosen = Opening {
        world: WorldId::Temperate,
        difficulty: Difficulty::Ruthless,
        mode: Mode::Campaign,
    };
    assert_eq!(opening, chosen);
    begin(&mut app);
    pass(&mut app, &hall, 3);
    assert_eq!(menu(&app), Menu::Playing);
    assert_eq!(super::saves::game(&app).cat(SEAT), cat);
}

#[test]
fn the_others_choose_for_themselves_alone_until_the_first_is_gone() {
    let hall = hall();
    let first = friend(&hall, FRIEND, Suit::Red);
    let mut app = asked(&hall, Some(code()));
    assert!(says(&mut app, "WORLD             DESERT") && !says(&mut app, "BEGIN"));
    press_key(&mut app, Key::ArrowUp);
    assert!(matches!(menu(&app), Menu::Lounge(Line::Ready, _)));
    press_key(&mut app, Key::ArrowDown);
    assert!(matches!(menu(&app), Menu::Lounge(Line::Suit, _)));
    // A suit that somebody has is passed over.
    for suit in [Suit::Green, Suit::Purple, Suit::Blue] {
        press(&mut app, &hall, Key::ArrowRight);
        assert_eq!(room(&app).people[1].cat.suit, suit);
    }
    hall.cut(FRIEND, true);
    drop(first);
    pass(&mut app, &hall, 110);
    assert_eq!(room(&app).you, 0, "the next in order is the first now");
    begin(&mut app);
    pass(&mut app, &hall, 3);
    assert_eq!(menu(&app), Menu::Playing);
}

#[test]
fn a_mark_on_a_row_that_is_no_longer_theirs_moves_to_one_that_is() {
    // Whoever was the first is the last once they have been away.
    let hall = hall();
    let (mut app, _other) = joined(&hall);
    pass(&mut app, &hall, 3);
    let first = room(&app);
    let last = Waiting {
        you: 1,
        ..first.clone()
    };
    for line in [Line::World, Line::Begin] {
        assert_eq!(line.within(&first), line);
        assert_eq!(line.within(&last), Line::Ready);
    }
    assert_eq!(Line::Race.within(&last), Line::Race);
    go_to(&mut app, Line::Begin);
    hall.cut(super::online::ME, true);
    pass(&mut app, &hall, 110);
    hall.cut(super::online::ME, false);
    pass(&mut app, &hall, 3);
    assert_eq!(room(&app).you, 1);
    assert!(matches!(menu(&app), Menu::Lounge(Line::Ready, _)));
}

#[test]
fn a_cat_lies_on_its_cushion_until_it_is_ready() {
    let hall = hall();
    let (mut app, mut other) = joined(&hall);
    pass(&mut app, &hall, 3);
    let art = Art::standard();
    for at in 0..2 {
        let (cushion, on) = picture(&mut app, Picture::Cushion(at)).unwrap();
        let suit = art.suit(Suit::ALL[at]).colour.into();
        assert_eq!(colour(&cushion, 's'), suit);
        let (cat, over) = picture(&mut app, Picture::Cat(at)).unwrap();
        assert_eq!(cat.rows[0].len(), 20, "it lies");
        assert!(over.y < on.y && over.bottom() < on.bottom());
        assert!(!cat.rows.concat().contains('s'), "without its suit");
        assert!(picture(&mut app, Picture::Prop(at)).is_some());
    }
    // Nobody has the others, and their humans stand by.
    for at in 2..SEATS {
        let (cushion, _) = picture(&mut app, Picture::Cushion(at)).unwrap();
        assert_eq!(colour(&cushion, 's'), art.human.overalls.into());
        assert!(picture(&mut app, Picture::Human(at)).is_some());
        assert!(picture(&mut app, Picture::Cat(at)).is_none());
        assert!(picture(&mut app, Picture::Prop(at)).is_none());
    }
    // The row that changes it says it too.
    let ready = |app: &App| composed_frame(app).matches("READY").count();
    assert_eq!(ready(&app), 1);
    other.choose(Choice::Ready, false);
    pass(&mut app, &hall, 3);
    assert_eq!(ready(&app), 2);
    let (cat, over) = picture(&mut app, Picture::Cat(1)).unwrap();
    let (_, on) = picture(&mut app, Picture::Cushion(1)).unwrap();
    assert_eq!(over.bottom(), on.y, "it stands on it");
    assert_eq!(colour(&cat, 's'), art.suit(Suit::Blue).colour.into());
    assert!(picture(&mut app, Picture::Prop(1)).is_none());
    assert!(picture(&mut app, Picture::Prop(0)).is_some());
    assert!(says(&mut app, "READY "));
}

#[test]
fn everybody_moves_and_each_cat_wakes_and_sleeps() {
    let hall = hall();
    let (mut app, _other) = joined(&hall);
    pass(&mut app, &hall, 3);
    let mut seen = [const { Vec::new() }; 4];
    for _ in 0..500 {
        pass(&mut app, &hall, 1);
        let shown = [
            Picture::Cat(0),
            Picture::Cat(1),
            Picture::Prop(0),
            Picture::Prop(1),
        ];
        for (picture_of, seen) in shown.into_iter().zip(&mut seen) {
            let (sprite, _) = picture(&mut app, picture_of).unwrap();
            let look = (sprite.rows, sprite.palette);
            if !seen.contains(&look) {
                seen.push(look);
            }
        }
    }
    let open = |(_, palette): &(_, Vec<(char, Color)>)| {
        let of = |part| palette.iter().find(|(own, _)| *own == part);
        of('k').unwrap().1 == of('e').unwrap().1
    };
    let awake = seen[0].iter().filter(|look| open(look)).count();
    assert_eq!(
        awake, 2,
        "its eyes are open for as many looks as they are shut"
    );
    let looks = seen.map(|seen| seen.len());
    assert_eq!(
        looks,
        [4, 4, 2, 2],
        "two breaths, awake or asleep, and two moves"
    );
}

#[test]
fn nothing_in_the_room_overlaps_or_leaves_it_at_any_size() {
    for size in [SMALLEST, TerminalSize::new(200, 50), LARGE, window(40)] {
        let hall = hall();
        let mut app = inside(&hall, size);
        let _others: Vec<_> = (3..6)
            .zip([Suit::Blue, Suit::Green, Suit::Purple])
            .map(|(who, suit)| friend(&hall, who, suit))
            .collect();
        pass(&mut app, &hall, 3);
        let layout: Layout = screen(&app);
        let (width, height) = layout.pixels();
        let view = Rect::new(0, 0, width as u16, height as u16);
        let (_, code) = picture(&mut app, Picture::Code).unwrap();
        for at in 0..SEATS {
            let parts = [
                Picture::Cushion(at),
                Picture::Human(at),
                Picture::Cat(at),
                Picture::Prop(at),
            ];
            for part in parts {
                let (_, area) = picture(&mut app, part).unwrap();
                assert_eq!(area.intersection(view), area, "{size:?}: {part:?}");
                assert!(area.y >= code.bottom(), "{size:?}: {part:?} under the code");
            }
            let (_, human) = picture(&mut app, Picture::Human(at)).unwrap();
            let (_, cat) = picture(&mut app, Picture::Cat(at)).unwrap();
            assert!(!human.intersects(cat), "{size:?}: {at}");
        }
        for at in 1..SEATS {
            let (_, before) = picture(&mut app, Picture::Cushion(at - 1)).unwrap();
            let (_, human) = picture(&mut app, Picture::Human(at)).unwrap();
            let is_last = at == SEATS - 1;
            assert!(is_last || !before.intersects(human), "{size:?}: {at}");
        }
    }
}

#[test]
fn the_bottom_line_says_whom_it_waits_for_or_more_of_what_is_marked() {
    let hall = hall();
    let (mut app, mut other) = joined(&hall);
    pass(&mut app, &hall, 3);
    let line = bottom_line(&app);
    let all = "Blue and you are not ready. It begins when you say so.";
    assert!(line.contains(all), "{line}");
    other.choose(Choice::Ready, false);
    pass(&mut app, &hall, 3);
    assert!(bottom_line(&app).contains("You are not ready."));
    go_to(&mut app, Line::Ready);
    press(&mut app, &hall, Key::Enter);
    let line = bottom_line(&app);
    assert!(line.contains("Everybody is ready. It begins"), "{line}");
    go_to(&mut app, Line::Race);
    app.update();
    let race = crate::game::manual::race(Race::Orange, &Rules::standard());
    assert!(bottom_line(&app).contains(&race[..40]));
    go_to(&mut app, Line::World);
    app.update();
    let world = crate::game::manual::world(WorldId::Desert, &Rules::standard());
    assert!(bottom_line(&app).contains(&world[..40]));
    // A line that is cut is said first, and the picture stays.
    hall.cut(super::online::ME, true);
    pass(&mut app, &hall, 2);
    assert!(bottom_line(&app).contains("No line yet:"));
    assert!(picture(&mut app, Picture::Cat(0)).is_some());
}

#[test]
fn a_terminal_without_key_releases_is_told_here_too() {
    let hall = hall();
    let mut app = inside(&hall, SMALLEST);
    reports_releases(&mut app, false);
    app.update();
    assert!(bottom_line(&app).contains("Walking is less exact here."));
    press_key(&mut app, Key::ArrowUp);
    app.update();
    assert!(bottom_line(&app).contains("You are not ready."));
}

#[test]
fn whoever_waits_is_named_in_two_rows_of_a_large_window() {
    let named = |name: &str, suit, is_ready| Sitter {
        name: name.parse().unwrap(),
        cat: Cat {
            suit,
            ..Cat::default()
        },
        is_ready,
    };
    let opening = OPENING;
    let room = |people, you| Waiting {
        code: Code::nth(0),
        opening,
        is_quick: false,
        people,
        you,
        clock: None,
    };
    let long = |is_ready| {
        let named = |suit| named("WWWWWWWW", suit, is_ready);
        Suit::ALL.map(named).to_vec()
    };
    for you in 0..4 {
        for is_ready in [false, true] {
            let line = wait_for(&room(long(is_ready), you));
            assert!(wrapped(&line, 288).len() <= 2, "{line}");
        }
    }
    let people = vec![
        named("ANN", Suit::Red, true),
        named("", Suit::Blue, false),
        named("BOB", Suit::Green, false),
    ];
    assert_eq!(
        wait_for(&room(people.clone(), 0)),
        "Blue and BOB are not ready. It begins when you say so."
    );
    assert_eq!(
        wait_for(&room(people, 1)),
        "BOB and you are not ready. It begins when ANN says so."
    );
    let people = vec![named("ANN", Suit::Red, false), named("", Suit::Blue, true)];
    assert_eq!(
        wait_for(&room(people, 1)),
        "ANN is not ready. It begins when ANN says so."
    );
    assert_eq!(Name::NONE.to_string(), "");
}

#[test]
fn in_a_large_window_the_room_is_in_letters() {
    let hall = hall();
    let mut app = inside(&hall, LARGE);
    app.update();
    assert!(
        !says(&mut app, "DIFFICULTY") && !says(&mut app, "ORANGE"),
        "no text"
    );
    let mut texts = app
        .world_mut()
        .query::<(&crate::game::lounge::Text, &PixelBlock)>();
    let texts: Vec<_> = texts.iter(app.world()).collect();
    let has = |text: &str, ink: char| {
        let is_in = |rows: &Vec<String>| contains(rows, text, ink, 'k');
        texts.iter().any(|(_, sprite)| is_in(&sprite.rows))
    };
    assert!(has("> RED <", 'n') && has("ORANGE", 'd') && has("BOT", 'd'));
    assert!(has("SUIT", 'b') && has("DIFFICULTY", 'd') && has("BEGIN", 'd'));
}

#[test]
fn the_way_back_is_the_box_with_the_code_in_it() {
    let hall = hall();
    let mut app = inside(&hall, SMALLEST);
    press_key(&mut app, character('?'));
    let (page, under) = (Page::About(Topic::Online), None);
    assert_eq!(open(&app), Open::Manual { page, under });
    press_key(&mut app, Key::Escape);
    assert!(
        matches!(menu(&app), Menu::Lounge(..)),
        "only the book shuts"
    );
    go_to(&mut app, Line::Race);
    press_key(&mut app, character('?'));
    let page = Page::About(Topic::Races);
    assert_eq!(open(&app), Open::Manual { page, under });
    press_key(&mut app, Key::Escape);
    press_key(&mut app, Key::Escape);
    app.update();
    assert_eq!(menu(&app), Menu::Title(Entry::Online));
    assert_eq!(open(&app), Open::Online(Field::Join));
    assert!(says(&mut app, &format!("JOIN         {}_", code())));
    assert!(
        picture(&mut app, Picture::Code).is_none(),
        "the room is gone"
    );
}
