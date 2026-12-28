//! The races' large faces: where they show, and how they move.

use std::cmp::Ordering;

use bevy_ecs::prelude::Component;

use super::events::befallen;
use super::reveal::{self, PLACES, over};
use super::summary::ranked;
use super::*;
use crate::game::portrait::{FACES, Portrait, SIDE};
use crate::game::{summary, title};
use crate::sim::{Cause, Clock, Gain, Race};

/// The face that shows: its rows, and what they cover of the world view.
fn portrait(app: &mut App) -> Option<(Vec<String>, Rect)> {
    let layout = screen(app);
    let world = app.world_mut();
    let mut faces = world.query_filtered::<(&PixelBlock, &Transform), With<Portrait>>();
    let (sprite, at) = faces.single(world).unwrap();
    (!sprite.rows.is_empty()).then(|| (sprite.rows.clone(), covered(&layout, sprite, at)))
}

/// Whether the ears of the face that shows are up.
pub(super) fn are_ears_up(app: &mut App) -> bool {
    let (rows, _) = portrait(app).unwrap();
    rows[..rows.len() / 4].concat().contains(['1', '4'])
}

/// How many pixels of the window one of a face's takes.
fn factor(app: &App) -> u16 {
    screen(app).sprites().factor() as u16
}

fn resize(app: &mut App, size: TerminalSize) {
    app.insert_resource(size);
    app.update();
}

/// The app at the choice of a race, in the second suit.
fn choosing(size: TerminalSize) -> App {
    let mut app = title_app(Rules::standard(), Duration::ZERO, size, 7);
    press_key(&mut app, character(' '));
    press_key(&mut app, Key::ArrowRight);
    press_key(&mut app, character(' '));
    app
}

/// Moves the box to `race`, and waits until its call is over.
fn look_at(app: &mut App, race: Race) {
    let place = |race| (race as usize % 3, race as usize / 3);
    while let Menu::Race(cat) = menu(app)
        && cat.race != race
    {
        let ((column, row), (to_column, to_row)) = (place(cat.race), place(race));
        let key = match (column.cmp(&to_column), row < to_row) {
            (Ordering::Less, _) => Key::ArrowRight,
            (Ordering::Greater, _) => Key::ArrowLeft,
            (Ordering::Equal, true) => Key::ArrowDown,
            (Ordering::Equal, false) => Key::ArrowUp,
        };
        press_key(app, key);
    }
    updates(app, 8);
}

#[test]
fn the_choice_shows_the_face_of_the_race_in_the_box_and_play_does_not() {
    for size in [SMALLEST, LARGE] {
        let mut app = choosing(size);
        let mut seen = Vec::new();
        for race in Race::ALL {
            look_at(&mut app, race);
            let (rows, at) = portrait(&mut app).unwrap();
            let (unit, side) = (factor(&app), SIDE as u16 * factor(&app));
            assert_eq!(at, Rect::new(88 * unit, 9 * unit, side, side));
            assert!(!seen.contains(&rows), "{race:?} has a face of its own");
            seen.push(rows);
            // The collar, in the middle of the frame's last row but one.
            let collar = pixel(&app, at.x + side / 2, at.bottom() - unit - 1);
            assert_eq!(collar, suit(1));
            let under = at.bottom()..at.bottom() + 18 * unit;
            let is_name = |x: &u16| under.clone().any(|y| pixel(&app, *x, y) == suit(1));
            let name: Vec<_> = (at.x..at.right()).filter(is_name).collect();
            let (left, right) = (name[0] - at.x, at.right() - 1 - name[name.len() - 1]);
            assert!(left.abs_diff(right) <= unit, "{race:?}: {left} and {right}");
        }
        press_key(&mut app, character(' '));
        updates(&mut app, 2);
        assert_eq!(portrait(&mut app), None);
    }
}

/// What each sprite of a screen covers, by what it is, all but the one under them.
fn covers<Picture: Component + Copy + PartialEq>(
    app: &mut App,
    floor: Picture,
) -> Vec<(Picture, Rect)> {
    let layout = screen(app);
    let world = app.world_mut();
    let mut pictures = world.query::<(&Picture, &PixelBlock, &Transform)>();
    pictures
        .iter(world)
        .filter(|(picture, sprite, _)| **picture != floor && !sprite.rows.is_empty())
        .map(|(picture, sprite, at)| (*picture, covered(&layout, sprite, at)))
        .collect()
}

#[test]
fn the_face_the_name_and_the_cats_keep_clear_of_each_other() {
    use title::Picture::{Backdrop, Figure, Frame};
    for size in [SMALLEST, window(25), LARGE] {
        let mut app = choosing(size);
        for race in Race::ALL {
            look_at(&mut app, race);
            let (_, face) = portrait(&mut app).unwrap();
            let covers = covers(&mut app, Backdrop);
            // The box, the name and nine cats.
            assert_eq!(covers.len(), 11);
            for (at, (picture, one)) in covers.iter().enumerate() {
                assert!(!one.intersects(face), "{race:?}: {picture:?} at {size:?}");
                for (other, two) in &covers[at + 1..] {
                    let pair = [*picture, *other];
                    let is_boxed = pair.contains(&Frame) && pair.contains(&Figure(race as usize));
                    assert!(is_boxed || !one.intersects(*two), "{race:?}: {pair:?}");
                }
            }
        }
    }
}

/// The face after each of the next `count` frames.
fn watch(app: &mut App, count: u32) -> Vec<Vec<String>> {
    let after = |_| {
        app.update();
        portrait(app).unwrap().0
    };
    (0..count).map(after).collect()
}

/// How often the face is another than in the frame before.
fn changes(seen: &[Vec<String>]) -> usize {
    seen.windows(2).filter(|two| two[0] != two[1]).count()
}

#[test]
fn a_face_blinks_every_four_seconds() {
    let mut app = choosing(SMALLEST);
    look_at(&mut app, Race::Tuxedo);
    let awake = portrait(&mut app).unwrap().0;
    let seen = watch(&mut app, 160);
    let shut: Vec<_> = seen.iter().filter(|rows| **rows != awake).collect();
    assert_eq!(shut.len(), 6, "two blinks of three frames in eight seconds");
    // Rows 20 to 29 of the face, under the frame's edge and a gap.
    for (row, (now, was)) in shut[0].iter().zip(&awake).enumerate() {
        assert!(now == was || (23..33).contains(&row), "row {row}");
    }
    // Another one looks on, though this one was about to blink.
    while portrait(&mut app).unwrap().0 == awake {
        app.update();
    }
    updates(&mut app, 70);
    press_key(&mut app, Key::ArrowRight);
    let seen = watch(&mut app, 30);
    assert_eq!(changes(&seen), 1, "only its mouth has moved");
}

#[test]
fn a_mouth_opens_at_the_call_and_not_without_sound() {
    let mut app = choosing(SMALLEST);
    let open_for = |app: &mut App, key: Key| {
        write_key(app, key.clone());
        let seen = watch(app, 12);
        write_release(app, key);
        let after = seen.last().unwrap();
        seen.iter().filter(|rows| *rows != after).count()
    };
    look_at(&mut app, Race::Void);
    assert_eq!(open_for(&mut app, Key::ArrowRight), 6, "0.3 seconds");
    // No music, and then no sound.
    press_key(&mut app, character('m'));
    press_key(&mut app, character('m'));
    assert_eq!(open_for(&mut app, Key::ArrowLeft), 0);
}

#[test]
fn only_a_siamese_goes_on_talking() {
    let mut app = choosing(SMALLEST);
    let mut count = |race| {
        look_at(&mut app, race);
        changes(&watch(&mut app, 30))
    };
    assert!(count(Race::Siamese) >= 8);
    assert_eq!(count(Race::Calico), 0);
}

#[test]
fn a_box_before_your_turn_has_your_face_with_its_ears_back_for_a_loss() {
    for (cause, gain, is_up) in [
        (Cause::Claim, Gain::Credits(75), true),
        (Cause::Vase, Gain::Credits(-40), false),
    ] {
        let mut app = befallen(cause, gain, SMALLEST);
        for size in [SMALLEST, window(25), LARGE] {
            resize(&mut app, size);
            assert_eq!(are_ears_up(&mut app), is_up, "{size:?}");
            let (_, at) = portrait(&mut app).unwrap();
            let unit = factor(&app);
            // A solid box, whose edge the collar meets.
            let beside = pixel(&app, at.right() + unit, at.y + at.height / 2);
            assert_eq!(beside, Color::Rgb(0, 0, 0));
            let edge = at.bottom() - unit;
            let [collar, edge] = [edge - 1, edge].map(|y| pixel(&app, at.x + at.width / 2, y));
            assert_eq!(collar, suit(0), "{size:?}");
            assert_eq!(edge, Art::standard().menu.dim.into(), "{size:?}");
            let frame = composed_frame(&app);
            let said = frame.lines().find_map(|line| line.split_once("You "));
            assert_eq!(said.is_none(), size == LARGE, "in our letters there");
            if let Some((left, _)) = said {
                let column = left.chars().count() as u16;
                assert!(
                    column > world_view(&app).x + at.right(),
                    "right of the face"
                );
            }
        }
    }
}

#[test]
fn a_face_goes_with_its_box() {
    let mut app = befallen(Cause::Vase, Gain::Credits(-40), SMALLEST);
    let seen = watch(&mut app, 12);
    assert_eq!(changes(&seen), 1, "it shuts its mouth after its call");
    press_key(&mut app, Key::Escape);
    app.update();
    assert_eq!(portrait(&mut app), None, "the pause box has none");
    press_key(&mut app, Key::Escape);
    app.update();
    assert!(portrait(&mut app).is_some());
    press_key(&mut app, character('m'));
    app.update();
    assert!(on_the_box(&mut app, "No music."));
    assert_eq!(portrait(&mut app), None, "and neither has passing text");
    run_until(
        &mut app,
        |phase| matches!(phase, Phase::Turn(turn) if matches!(turn.clock, Clock::Running(_))),
    );
    app.update();
    assert_eq!(portrait(&mut app), None);
}

/// The frame's colour of the face that shows, its rows, and what they cover.
fn framed(app: &mut App) -> (Color, Vec<String>, Rect) {
    let (rows, at) = portrait(app).unwrap();
    (pixel(app, at.x, at.y), rows, at)
}

#[test]
fn whoever_owns_the_most_has_their_face_beside_the_summary() {
    let mut app = app();
    assert_eq!(portrait(&mut app), None, "nobody has earned it yet");
    play_round(&mut app);
    let first = ranked(&app)[0].0;
    let cat = view(&app).colony.cats[usize::from(first.0)];
    // The fur between the eyes is of whoever the first row is about.
    let head = FACES[cat.race as usize].lines().nth(24).unwrap();
    let part = head.chars().nth(24).unwrap();
    let palette = Art::standard().cat_palette(cat);
    let fur = palette.iter().find(|(it, _)| *it == part).unwrap().1;
    for size in [SMALLEST, window(25), LARGE] {
        resize(&mut app, size);
        let (frame, rows, at) = framed(&mut app);
        assert_eq!(frame, suit(first.0.into()), "{size:?}");
        assert!(!rows.concat().contains('Y'), "no crown yet");
        let unit = factor(&app);
        assert_eq!(pixel(&app, at.x + 26 * unit, at.y + 27 * unit), fur);
        for (picture, one) in covers(&mut app, summary::Picture::Floor) {
            assert!(!one.intersects(at), "{picture:?} at {size:?}");
        }
        let frame = composed_frame(&app);
        let text = frame.lines().find(|line| line.contains("MONEY"));
        let end = text.and_then(|line| line.chars().position(|it| it == 'M'));
        let end = end.map_or(0, |column| column as u16 + 58);
        assert!(end <= world_view(&app).x + at.x, "right of the text");
    }
    resize(&mut app, SMALLEST);
    leave_table(&mut app);
    assert_eq!(portrait(&mut app), None);
}

/// The frame's colour at this size, whether a human is in it, and whether there is
/// a crown on them.
fn at_the_end(app: &mut App, size: TerminalSize) -> (Color, bool, bool) {
    resize(app, size);
    let (frame, rows, at) = framed(app);
    let art = Art::standard();
    let is_there = |ink: char, colour: Color| {
        let mut rows = rows.iter().zip(at.y..);
        let point = rows.find_map(|(row, y)| Some((at.x + row.find(ink)? as u16, y)));
        point.is_some_and(|(x, y)| pixel(app, x, y) == colour)
    };
    // Under the middle of the crown is the head, and not what is behind it.
    let middle = |row: &String| row.as_bytes()[row.len() / 2];
    let middle: Vec<_> = rows.iter().map(middle).collect();
    let last = middle.iter().rposition(|it| b"YR".contains(it)).unwrap();
    assert!(last < middle.len() / 3 && middle[last + 1] != b'I');
    let is_human = is_there('x', art.human.lens.into());
    (
        frame,
        is_human,
        is_there('Y', art.summary.crown[0].1.into()),
    )
}

#[test]
fn whoever_wins_has_a_crown_and_the_humans_take_the_place_of_a_trader() {
    // The humans are ahead of everyone, and then of all but one.
    for (escapee, is_theirs) in [(PLACES[0], true), (PLACES[1], false)] {
        let mut app = over(reveal::rules(escapee), SMALLEST);
        let first = suit(ranked(&app)[0].0.0.into());
        let trader = (first, false, true);
        let human = (Art::standard().human.overalls.into(), true, true);
        let before = [SMALLEST, LARGE].map(|size| at_the_end(&mut app, size));
        assert_eq!(before, [trader; 2], "a trader first");
        press_key(&mut app, character(' '));
        let after = [SMALLEST, LARGE].map(|size| at_the_end(&mut app, size));
        assert_eq!(after, [if is_theirs { human } else { trader }; 2]);
    }
}
