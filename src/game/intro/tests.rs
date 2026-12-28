//! The pictures at every size of window, without an app.

use plurimus::ratatui_core::style::Color;

use super::*;
use crate::game::art::{
    BOX, CITY, CLERK, CROW, DOG, EARTH, MACHINE, MOUSE, PARASITE, PLANT, SLUMPED,
};
use crate::game::layout::{LARGE, MINIMUM, screen_layout};
use crate::game::tests::hull;

/// Draws every scene after each of its steps in a window of `size` cells, and shows `each`
/// its words and the colours of its pixels.
fn drawn(
    size: (u16, u16),
    mut each: impl FnMut((Shot, usize), &[stage::Sign], &dyn Fn(usize, usize) -> Color),
) {
    let art = Art::standard();
    let layout = screen_layout(size.0, size.1).expect("the window is large enough");
    for scene in &SCENES {
        for step in 0..=scene.steps {
            let mut paint = Paint::new(layout.pixels(), art.menu.space.into());
            let mut stage = staged(&layout, &art, &mut paint);
            stage.draw(scene.shot, step);
            let signs = stage.signs;
            let (rows, palette) = paint.into_sprite();
            assert_eq!(sprite::size(&rows), layout.pixels());
            let colour = |x: usize, y: usize| {
                let ink = rows[y].as_bytes()[x] as char;
                palette.iter().find(|(own, _)| *own == ink).unwrap().1
            };
            each((scene.shot, step), &signs, &colour);
        }
    }
}

#[test]
fn words_in_a_small_window_are_on_one_colour_and_off_each_other() {
    for size in [MINIMUM, (200, 56), (287, 91), (144, 200)] {
        let mut count = 0;
        drawn(size, |when, signs, colour| {
            let mut taken = Vec::new();
            for sign in signs {
                count += 1;
                for column in (sign.at.0..).take(sign.text.len()) {
                    let cell = (column, sign.at.1);
                    assert!(!taken.contains(&cell), "{when:?}: {sign:?} covers another");
                    taken.push(cell);
                    let halves = [0, 1].map(|half| colour(column, 2 * sign.at.1 + half));
                    let ground = sign.style.bg.unwrap();
                    assert_eq!(halves, [ground; 2], "{when:?}: {sign:?}");
                }
            }
        });
        assert!(count > 100, "{count} words at {size:?}");
    }
}

#[test]
fn a_large_window_has_every_word_in_the_picture() {
    for size in [LARGE, (330, 100), (500, 130)] {
        drawn(size, |when, signs, _| assert_eq!(signs, [], "{when:?}"));
    }
}

#[test]
fn the_ship_is_there_until_it_has_left() {
    let hull = hull();
    for size in [MINIMUM, (200, 56), (500, 130)] {
        let layout = screen_layout(size.0, size.1).unwrap();
        let (width, height) = layout.pixels();
        let mut there = Vec::new();
        drawn(size, |(shot, _), _, colour| {
            if shot == Shot::Leave {
                let mut pixels = (0..height).flat_map(|y| (0..width).map(move |x| (x, y)));
                there.push(pixels.any(|(x, y)| colour(x, y) == hull));
            }
        });
        let (last, before) = there.split_last().unwrap();
        assert!(!last && before.iter().all(|it| *it), "{size:?}: {there:?}");
    }
}

#[test]
fn every_letter_of_a_prop_has_a_colour_and_every_prop_halves_evenly() {
    let story = Art::standard().story;
    let letters = |palette: &[(char, _)]| palette.iter().map(|(ink, _)| *ink).collect::<String>();
    let props = letters(&story.props);
    let clerk = letters(&story.clerk) + "hswt";
    let machine = letters(&story.machine);
    let things = [BOX, CITY, CROW, DOG, EARTH, MOUSE, PARASITE]
        .into_iter()
        .chain(PLANT)
        .map(|sprite| (sprite, &props));
    let people = [CLERK, SLUMPED].map(|sprite| (sprite, &clerk));
    let all = things.chain(people).chain([(MACHINE, &machine)]);
    for (sprite, inks) in all {
        let rows: Vec<_> = sprite.lines().collect();
        let wide = rows[0].len();
        assert_eq!((rows.len() % 2, wide % 2), (0, 0), "{sprite}");
        assert!(rows.iter().all(|row| row.len() == wide), "{sprite}");
        let mut painted = sprite.chars().filter(|ink| !matches!(ink, '.' | '\n'));
        assert!(painted.all(|ink| inks.contains(ink)), "{sprite}");
    }
}

#[test]
fn every_line_fits_the_smallest_window_of_each_kind() {
    for Scene { line, .. } in &SCENES {
        assert!(line.len() <= usize::from(MINIMUM.0), "{line}");
        assert!(
            crate::game::letters::wrapped(line, LARGE.0.into()).len() <= 2,
            "{line}"
        );
    }
}
