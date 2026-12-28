//! A turn on screen: the base and its rooms, the human that follows, the way
//! out, and the prompts.

use std::ops::Range;

use super::summary::shows;
use super::worlds::has;
use super::*;
use crate::game::art::Look;
use crate::game::letters;
use crate::game::port::{Stock, palette, rows};
use crate::game::title::NAME;
use crate::sim::{CORRIDOR_WAY, Deed, Doors, Hands, Room};

/// Your turn, with the cat walked into a room.
fn in_room(room: Room) -> App {
    let mut app = app();
    until_your_turn(&mut app);
    walk_to(&mut app, room);
    app
}

/// Holds one key or the other until the cat is there along one axis.
fn walk_until(app: &mut App, keys: [Key; 2], axis: fn(Position) -> i32, to: i32) {
    let [less, more] = keys;
    let key = if to < axis(indoors(app)) { less } else { more };
    write_key(app, key.clone());
    while (axis(indoors(app)) - to).abs() > 500 {
        app.update();
    }
    write_release(app, key);
    app.update();
}

/// Walks to the corridor and along it.
pub(super) fn walk_along(app: &mut App, x: i32) {
    walk_until(app, [Key::ArrowUp, Key::ArrowDown], |at| at.y, CORRIDOR_WAY);
    walk_until(app, [Key::ArrowLeft, Key::ArrowRight], |at| at.x, x);
}

/// Walks to the middle of a room.
pub(super) fn walk_to(app: &mut App, room: Room) {
    let to = room.floor().middle();
    walk_along(app, to.x);
    walk_until(app, [Key::ArrowUp, Key::ArrowDown], |at| at.y, to.y);
    assert_eq!(Room::at(indoors(app)), Some(room));
}

/// Where your cat's feet are in the base, in pixels.
fn feet(app: &App) -> (u16, u16) {
    let at = indoors(app);
    ((at.x / SUBPIXELS) as u16, (at.y / SUBPIXELS) as u16)
}

/// The columns among `xs` with a pixel of this colour somewhere in `ys`.
fn columns(app: &App, xs: Range<u16>, ys: Range<u16>, ink: Color) -> Vec<u16> {
    let is_there = |x: &u16| ys.clone().any(|y| pixel(app, *x, y) == ink);
    xs.filter(is_there).collect()
}

/// The ways out of a base in the middle of the map.
const OPEN: Doors = Doors {
    west: true,
    east: true,
};

#[test]
fn the_base_shows_its_rooms_and_prices() {
    let mut app = app();
    until_your_turn(&mut app);
    updates(&mut app, 2);
    insta::assert_snapshot!(composed_frame(&app));
}

/// The base in a window this large, with so many humans in the Depot.
fn base(size: TerminalSize, stock: i32) -> Vec<String> {
    let layout = screen_layout(size.cols, size.rows).unwrap();
    let stock = Stock {
        humans: stock,
        human_price: 80,
        outfit_price: 25,
        visit: Some(3),
    };
    rows(&layout, &Rules::standard(), OPEN, stock)
}

#[test]
fn the_base_is_drawn_whole_and_in_colour_at_every_size() {
    let palette = palette(&Art::standard(), WorldId::default());
    let inks: Vec<char> = palette.into_iter().map(|(ink, _)| ink).collect();
    // The first of two with the same letter would hide the other.
    let is_repeated = |ink: char| inks.iter().filter(|other| **other == ink).count() > 1;
    assert_eq!(inks.iter().find(|ink| is_repeated(**ink)), None);
    for plot in 16_u16..=70 {
        let rows = base(window(plot), 3);
        assert_eq!(rows.len(), usize::from(5 * plot).next_multiple_of(2));
        assert!(rows.iter().all(|row| row.len() == usize::from(9 * plot)));
        let mut drawn = rows.iter().flat_map(|row| row.chars());
        let stray = drawn.find(|ink| !inks.contains(ink));
        assert_eq!(stray, None, "plots of {plot}");
    }
}

#[test]
fn nothing_stands_where_a_cat_can_walk() {
    let rows = base(SMALLEST, 12);
    for room in Room::ALL {
        let floor = room.floor();
        let (left, right) = (floor.left as usize, floor.right() as usize);
        let walked = &rows[floor.top as usize..floor.bottom() as usize];
        let ink = &walked[0][left..=left];
        let is_bare = |row: &String| row[left..right].chars().all(|it| ink.contains(it));
        assert!(walked.iter().all(is_bare), "{room:?}");
    }
}

#[test]
fn the_depot_s_stalls_count_its_humans_up_to_twelve() {
    // Every human has a row of two pixels of hair, each of six kinds, and every
    // free stall a row of straw.
    let count = |stock, ink: &str| {
        let rows = base(SMALLEST, stock);
        let counts = rows.iter().map(|row| row.matches(ink).count());
        counts.sum::<usize>()
    };
    for (stock, humans) in [(0, 0), (1, 1), (5, 5), (12, 12), (17, 12)] {
        let hair = ["AA", "CC", "HH", "JJ", "KK", "LL"].map(|ink| count(stock, ink));
        assert_eq!(hair.iter().sum::<usize>(), humans, "{stock} humans");
        assert!(hair.iter().max().unwrap() - hair.iter().min().unwrap() <= 1);
        assert_eq!(count(stock, "ZZZZZ"), 12 - humans, "{stock} humans");
    }
}

#[test]
fn the_informant_s_word_is_told_and_stays_in_the_room() {
    let mut app = in_room(Room::Informant);
    assert!(says(&mut app, "A word on how the humans are, 40."));
    press_key(&mut app, character(' '));
    app.update();
    let word = "Trouble next round? Out of the question";
    assert!(says(&mut app, word));
    updates(&mut app, 400);
    assert!(says(&mut app, word), "when it is no longer news");
}

#[test]
fn the_floors_have_what_a_human_and_the_next_visit_take_now() {
    let layout = screen_layout(LARGE.cols, LARGE.rows).unwrap();
    for (human_price, visit, signs) in [
        (80, Some(3), ["80", "3 ALLOY"]),
        (160, Some(7), ["160", "7 ALLOY"]),
        (80, None, ["80", "DONE"]),
    ] {
        let stock = Stock {
            humans: 3,
            human_price,
            outfit_price: 25,
            visit,
        };
        let base = rows(&layout, &Rules::standard(), OPEN, stock);
        for (text, room) in signs.into_iter().zip([Room::Depot, Room::Vet]) {
            let (sign, area) = (letters::rows(text), room.area());
            let left = (2 * area.left + area.width) as usize - sign[0].len() / 2;
            let is_there = (0..155).any(|y| has(&base, &sign, (left, y), Some('T')));
            assert!(is_there, "{text}");
        }
    }
}

/// How many pixels of the world view are in this colour.
fn pixels_in(app: &App, ink: Color) -> usize {
    let world = world_view(app);
    let row = |y| columns(app, 0..world.width, y..y + 1, ink).len();
    (0..2 * world.height).map(row).sum()
}

#[test]
fn the_base_on_screen_keeps_up_with_the_depot_and_comes_back() {
    let mut app = in_room(Room::Depot);
    let straw = Art::standard().ink('Z');
    let empty_stalls = |app: &App| pixels_in(app, straw) / 5;
    let waiting = view(&app).colony.depot as usize;
    assert_eq!(empty_stalls(&app), 12 - waiting);
    press_key(&mut app, character(' '));
    app.update();
    assert_eq!(empty_stalls(&app), 13 - waiting, "one is bought");
    walk_along(&mut app, 20 * SUBPIXELS);
    walk_out(&mut app, Key::ArrowLeft);
    assert_eq!(empty_stalls(&app), 0, "the map");
    write_key(&mut app, Key::ArrowRight);
    while matches!(your_turn(&app).place, Place::Map(_)) {
        app.update();
    }
    write_release(&mut app, Key::ArrowRight);
    app.update();
    assert_eq!(empty_stalls(&app), 13 - waiting);
}

#[test]
fn a_large_window_has_names_and_prices_in_letters_and_no_text() {
    let mut app = sized_app(Duration::ZERO, LARGE);
    until_your_turn(&mut app);
    updates(&mut app, 2);
    let white = Art::standard().ink('T');
    for (text, room) in [
        ("RATIONS", Room::Outfitter(Good::Rations)),
        ("25", Room::Outfitter(Good::Nepeta)),
        ("THE VET", Room::Vet),
        (NAME, Room::Depot),
        ("80", Room::Depot),
        ("20", Room::Survey),
        ("MILK BAR", Room::MilkBar),
    ] {
        let rows = letters::rows(text);
        let area = room.area();
        let left = (2 * area.left + area.width) as usize - rows[0].len() / 2;
        let is_there = (0..155).any(|y| shows(&app, &rows, (left, y), white));
        assert!(is_there, "{text}");
    }
    assert!(!composed_frame(&app).contains("RATIONS"));
}

#[test]
fn the_depots_sign_fits_its_wall_in_every_window() {
    for plot in 16..=70 {
        let window = window(plot);
        let layout = screen_layout(window.cols, window.rows).unwrap();
        let wall = Room::Depot.area().width as usize * usize::from(layout.plot) / 16;
        // A small window has the price beside it, a letter to a pixel's width.
        let sign = if layout.sprites() == SpriteSize::Half {
            NAME.len() + " 80".len()
        } else {
            letters::width(NAME)
        };
        assert!(sign <= wall, "at {plot}");
    }
}

#[test]
fn the_bottom_line_offers_what_the_room_sells_and_says_what_you_got() {
    let mut app = in_room(Room::Depot);
    updates(&mut app, 60);
    let waiting = view(&app).colony.depot;
    let offer = format!("Humans, 80 each. They come with nothing. Humans waiting: {waiting}.");
    assert!(composed_frame(&app).contains(&offer));
    press_key(&mut app, character(' '));
    let is_plain = |hands| matches!(hands, Hands::Human { job: None, .. });
    assert!(is_plain(your_turn(&app).hands));
    assert!(composed_frame(&app).contains("One human. It follows you."));
    walk_to(&mut app, Room::Outfitter(Good::Alloy));
    assert_eq!(your_turn(&app).offer, Ok(Deed::Equip(Good::Alloy)));
    press_key(&mut app, character(' '));
    assert!(composed_frame(&app).contains("Equipped for Alloy."));
    press_key(&mut app, character(' '));
    assert!(composed_frame(&app).contains("That has been done already."));
}

#[test]
fn walking_on_takes_old_news_down() {
    let mut app = in_room(Room::Depot);
    press_key(&mut app, character(' '));
    write_key(&mut app, Key::ArrowRight);
    updates(&mut app, 2);
    let frame = composed_frame(&app);
    assert!(!frame.contains("One human. It follows you."), "{frame}");
}

/// What the human with your cat looks like.
fn led_look(app: &App) -> Look {
    let looks = Art::standard().human.looks;
    looks[app.world().resource::<Play>().faces().led() % looks.len()].clone()
}

#[test]
fn the_human_you_buy_is_the_one_whose_stall_empties() {
    let mut app = in_room(Room::Depot);
    let looks = Art::standard().human.looks;
    let mut last = view(&app).colony.depot as usize;
    assert!(last > 1, "someone is left to compare with");
    // How many columns of the lower rooms have the hair of this look in them.
    let hair = |app: &App, look: &Look| columns(app, 0..144, 50..80, look.hair.into()).len();
    let before = hair(&app, &looks[(last - 1) % looks.len()]);
    press_key(&mut app, character(' '));
    app.update();
    last -= 1;
    assert_eq!(app.world().resource::<Play>().faces().led(), last);
    walk_to(&mut app, Room::Outfitter(Good::Power));
    assert!(hair(&app, &led_look(&app)) < before, "gone from the stalls");
    press_key(&mut app, character(' '));
    app.update();
    let (brim, _) = Art::standard().jobs[Good::Power as usize].hat[1];
    assert_ne!(columns(&app, 0..144, 0..31, brim.into()), []);
}

#[test]
fn a_human_put_to_work_looks_the_same_when_you_come_back_for_them() {
    let mut app = app();
    leave_table(&mut app);
    // The plot west of the base.
    press_key(&mut app, Key::ArrowLeft);
    press_key(&mut app, character(' '));
    run_until(
        &mut app,
        |phase| matches!(phase, Phase::Turn(turn) if turn.seat == SEAT),
    );
    walk_to(&mut app, Room::Depot);
    press_key(&mut app, character(' '));
    let bought = led_look(&app);
    walk_to(&mut app, Room::Outfitter(Good::Power));
    press_key(&mut app, character(' '));
    walk_along(&mut app, 20 * SUBPIXELS);
    walk_out(&mut app, Key::ArrowLeft);
    write_key(&mut app, Key::ArrowLeft);
    while your_turn(&app).offer != Ok(Deed::Place) {
        app.update();
    }
    write_release(&mut app, Key::ArrowLeft);
    updates(&mut app, 2);
    press_key(&mut app, character(' '));
    assert_eq!(your_turn(&app).hands, Hands::Empty, "at work");
    assert_ne!(led_look(&app), bought);
    press_key(&mut app, character(' '));
    assert!(matches!(your_turn(&app).hands, Hands::Human { .. }));
    assert_eq!(led_look(&app), bought);
}

#[test]
fn a_human_follows_the_cat_in_the_colour_of_its_job() {
    let art = Art::standard();
    let mut app = in_room(Room::Depot);
    let overalls = Color::from(art.human.overalls);
    // The corridor, which has nothing else in these colours.
    let columns = |app: &App, ink: Color| columns(app, 0..144, 31..44, ink);
    press_key(&mut app, character(' '));
    walk_along(&mut app, 100 * SUBPIXELS);
    let human = columns(&app, overalls);
    assert_eq!(human.len(), 7, "{human:?}");
    let cat = columns(&app, suit(0));
    assert!(human[6] < cat[0], "behind a cat going right");
    assert!(cat[0] - human[0] < 15, "and close");
    // The third row down is hair at the back and skin in front.
    let face = |x: u16| pixel(&app, human[0] + x, feet(&app).1 - 13 + 2);
    let look = led_look(&app);
    assert_eq!(face(1), look.hair.into(), "facing right too");
    assert_eq!(face(5), look.skin.into());

    walk_to(&mut app, Room::Outfitter(Good::Power));
    press_key(&mut app, character(' '));
    walk_along(&mut app, 20 * SUBPIXELS);
    assert_eq!(columns(&app, overalls), []);
    let human = columns(&app, art.jobs[1].colour.into());
    let cat = columns(&app, suit(0));
    assert!(human[0] > cat[cat.len() - 1], "behind a cat going left");
}

#[test]
fn each_visit_to_the_vet_shows_more_steel_and_the_next_price() {
    let art = Art::standard();
    for size in [SMALLEST, LARGE] {
        let mut rules = Rules::standard();
        rules.market.goods[Good::Alloy as usize].stock = 15;
        let mut app = ruled_app(rules, Duration::ZERO, size, 7);
        until_your_turn(&mut app);
        walk_to(&mut app, Room::Depot);
        press_key(&mut app, character(' '));
        walk_to(&mut app, Room::Vet);
        // In a large window the cat is in front of the floor's sign.
        let has_sign = |app: &App, price: &str| {
            let sign = format!("THE VET {price}");
            size == LARGE || composed_frame(app).contains(&sign)
        };
        let steel = |app: &App| pixels_in(app, art.human.steel.into());
        let mut before = steel(&app);
        assert_eq!(before, 0, "{size:?}");
        for (alloy, line) in [
            (3, "The human has been improved. It has an arm"),
            (5, "The human has been improved again."),
            (7, "The Vet has run out of human to improve."),
        ] {
            assert!(has_sign(&app, &format!("{alloy} ALLOY")), "{alloy}");
            updates(&mut app, 100);
            let offer = format!("The Vet improves your human for {alloy} Alloy.");
            assert!(says(&mut app, &offer), "{offer}");
            press_key(&mut app, character(' '));
            assert!(says(&mut app, line), "{line}");
            let now = steel(&app);
            assert!(now > before, "{size:?}, {line}: {now}");
            before = now;
        }
        assert!(has_sign(&app, "DONE"));
        updates(&mut app, 100);
        let done = "There is nothing left to improve.";
        assert!(says(&mut app, done), "in the room");
        press_key(&mut app, character(' '));
        assert!(says(&mut app, done), "asked");
    }
}

#[test]
fn whoever_stands_lower_is_in_front() {
    let mut app = in_room(Room::Depot);
    press_key(&mut app, character(' '));
    walk_to(&mut app, Room::Outfitter(Good::Power));
    let (x, y) = feet(&app);
    // The human comes in below the cat, with its head at the cat's feet.
    let hair = Color::from(led_look(&app).hair);
    let row = |y: u16| {
        (x - 9..x + 9)
            .filter(|x| pixel(&app, *x, y) == hair)
            .count()
    };
    let widest = (y - 5..y).map(row).max();
    assert_eq!(widest, Some(5), "all of its hair shows");
}

#[test]
fn a_human_comes_out_of_the_base_with_the_cat() {
    let mut app = in_room(Room::Depot);
    press_key(&mut app, character(' '));
    walk_along(&mut app, 20 * SUBPIXELS);
    walk_out(&mut app, Key::ArrowLeft);
    let art = Art::standard();
    let columns = |ink: Color| columns(&app, 48..80, 30..48, ink);
    let cat = columns(suit(0));
    let human = columns(art.human.overalls.into());
    assert!(human[0] > cat[cat.len() - 1], "behind it, not in its way");
    assert_eq!(human.len(), 4, "as small as the map has them");
}

#[test]
fn walking_out_shows_the_map_with_the_cat_beside_the_base() {
    let mut app = app();
    until_your_turn(&mut app);
    let wall = Art::standard().ink('W');
    assert_eq!(pixel(&app, 40, 1), wall);
    assert!(composed_frame(&app).contains("SURVEY 20"));
    walk_out(&mut app, Key::ArrowRight);
    app.update();
    assert_ne!(pixel(&app, 40, 1), wall);
    let frame = composed_frame(&app);
    assert!(!frame.contains("SURVEY 20"), "its signs are gone");
    assert!(frame.contains("The base is the way back in."), "{frame}");
    let beside = (80..96).any(|x| (32..48).any(|y| pixel(&app, x, y) == suit(0)));
    assert!(beside);
    let Place::Map(at) = your_turn(&app).place else {
        panic!();
    };
    assert_eq!(PlotId::under(at), PlotId::at(5, 2));
}

#[test]
fn the_cat_turns_to_face_the_way_it_walks() {
    let mut app = app();
    until_your_turn(&mut app);
    let floor = Art::standard().ink('F');
    // Whether the floor shows at each end of a row the tail is on. The tail
    // trails behind, so it is on the right of a cat facing left.
    let floor_at_ends = |app: &App| {
        let (x, y) = feet(app);
        let (left, tail) = (x - 4, y - 11 + 5);
        (
            pixel(app, left, tail) == floor,
            pixel(app, left + 7, tail) == floor,
        )
    };
    for (key, expected) in [
        (Key::ArrowLeft, (true, false)),
        (Key::ArrowRight, (false, true)),
        (Key::ArrowUp, (false, true)),
    ] {
        write_key(&mut app, key.clone());
        updates(&mut app, 3);
        write_release(&mut app, key.clone());
        updates(&mut app, 3);
        assert_eq!(floor_at_ends(&app), expected, "after {key:?}");
    }
}

#[test]
fn the_cat_is_drawn_between_its_last_two_places() {
    let rules = Rules {
        walk_speed: 4 * SUBPIXELS as u16,
        ..Rules::standard()
    };
    let mut play = Play::new(rules, 7, crate::sim::Cat::default());
    let is_yours = |play: &Play| play.walker().is_some_and(|walker| walker.seat == SEAT);
    while !is_yours(&play) {
        // Through the landing, the table and the lift-off.
        let phase = &play.view().phase;
        if matches!(
            phase,
            Phase::Arrival(_) | Phase::Standings { .. } | Phase::Departure(_)
        ) {
            play.say(Input::Act);
        }
        play.run_frame(TICK);
    }
    let along = |play: &Play| play.walker().unwrap().feet.0 as i32;
    play.say(Input::Walk(Some(Direction::East)));
    play.run_frame(TICK);
    assert_eq!(along(&play), 72);
    play.run_frame(TICK / 2);
    assert_eq!(along(&play), 74);
    play.run_frame(TICK / 2);
    assert_eq!(along(&play), 76);
}
