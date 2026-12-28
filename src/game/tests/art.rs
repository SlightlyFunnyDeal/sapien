//! The art the game ships with, before any of it is on a screen.

use super::*;
use crate::game::art::{CAT_ASLEEP, CAT_POUNCE, DUNE, FENCE, OASIS, human_palette};
use crate::game::portrait::{EYES, FACES, HUMAN, MOUTH, Who};
use crate::game::sprite;
use crate::sim::Race;

#[test]
fn the_shipped_art_has_nine_races_and_four_suits() {
    let art = Art::standard();
    assert_eq!(art.races.len(), 9);
    assert_eq!(art.suits.len(), 4);
    assert_eq!(art.jobs.len(), JOB_ICONS.len(), "every job has its icon");
    for (frames, size) in [
        (CAT_WALK, CAT),
        (CAT_OUTSIDE, (5, 6)),
        (CAT_ASLEEP, (20, 10)),
        (HUMAN_WALK, (7, 13)),
        (HUMAN_OUTSIDE, (4, 8)),
    ] {
        let halved = frames.map(|art| SpriteSize::Half.rows(art));
        let drawn = frames.map(|art| sprite::size(&SpriteSize::Full.rows(art)));
        assert_eq!(drawn, [(2 * size.0, 2 * size.1); 2]);
        for rows in &halved {
            assert_eq!(rows.len(), size.1);
            assert!(rows.iter().all(|row| row.len() == size.0), "{rows:?}");
        }
        assert_ne!(
            halved[0], halved[1],
            "a stride or a breath shows in a small window"
        );
    }
    let square =
        |art: &str, side| art.lines().count() == side && art.lines().all(|row| row.len() == side);
    let filling = [PORT, RIVER, OASIS, FENCE];
    assert!(
        filling.iter().all(|art| square(art, 32)),
        "each fills its plot"
    );
    assert_eq!(sprite::size(&SpriteSize::Full.rows(DUNE)), (28, 16));
    let ship: Vec<&str> = SHIP.lines().collect();
    assert_eq!((ship.len(), ship[0].len()), (20, 32), "it halves evenly");
    let inked = |letter: char| {
        art.ship
            .iter()
            .any(|(ink, _)| *ink == letter.to_ascii_lowercase())
    };
    assert!(
        SHIP.chars()
            .all(|letter| letter == '.' || letter == '\n' || inked(letter))
    );
    assert!(JOB_ICONS.iter().all(|icon| square(icon, 14)));
    assert!(MOUND.lines().all(|row| row.len() == 14));
    assert!(Art::from_ron("(races: [])").is_err());
}

/// A race's upright cat in a red suit.
fn look(race: Race, size: SpriteSize) -> Vec<Option<Color>> {
    coloured(race, &size.rows(CAT_WALK[0]).concat())
}

/// A picture of a cat of this race in a red suit, pixel by pixel: none where it is
/// clear.
fn coloured(race: Race, picture: &str) -> Vec<Option<Color>> {
    let cat = Cat {
        race,
        ..Cat::default()
    };
    painted(&Art::standard().cat_palette(cat), picture)
}

/// A picture in these colours, pixel by pixel.
fn painted(palette: &[(char, Color)], picture: &str) -> Vec<Option<Color>> {
    let colour = |letter| palette.iter().find(|(own, _)| *own == letter);
    let pixels = picture.chars().filter(|letter| *letter != '\n');
    pixels
        .map(|letter| colour(letter).map(|(_, colour)| *colour))
        .collect()
}

#[test]
fn every_race_colours_each_part_of_a_cat_once() {
    let art = Art::standard();
    let frames = [CAT_WALK, CAT_OUTSIDE, CAT_POUNCE, CAT_ASLEEP]
        .concat()
        .concat();
    let is_on_all = |letter: char| !"27904\n.".contains(letter);
    for race in Race::ALL {
        let palette = art.cat_palette(Cat {
            race,
            ..Cat::default()
        });
        let count = |letter| palette.iter().filter(|(own, _)| *own == letter).count();
        for letter in frames
            .to_ascii_lowercase()
            .chars()
            .filter(|it| is_on_all(*it))
        {
            assert_eq!(count(letter), 1, "{race:?} has one colour for {letter}");
        }
        for (letter, _) in &palette {
            assert_eq!(count(*letter), 1, "{race:?} has one colour for {letter}");
            assert!(frames.contains(*letter), "no cat has a {letter}: {race:?}");
        }
    }
}

/// Fails when two of these look alike in grey.
fn assert_apart(looks: [Vec<Option<Color>>; 9]) {
    let light = |pixel: Option<Color>| match pixel {
        Some(Color::Rgb(red, green, blue)) => {
            (i32::from(red) * 30 + i32::from(green) * 59 + i32::from(blue) * 11) / 100
        }
        _ => -100,
    };
    for (at, one) in looks.iter().enumerate() {
        for (other_at, other) in looks.iter().enumerate().skip(at + 1) {
            let pairs = one.iter().zip(other);
            let apart = pairs.filter(|(a, b)| (light(**a) - light(**b)).abs() > 40);
            let share = 100 * apart.count() / one.len();
            let who = (Race::ALL[at], Race::ALL[other_at]);
            assert!(share >= 5, "{who:?}, {} pixels: {share}%", one.len());
        }
    }
}

#[test]
fn no_two_races_look_alike_even_in_grey() {
    for size in [SpriteSize::Half, SpriteSize::Full] {
        assert_apart(Race::ALL.map(|race| look(race, size)));
    }
    let head = |race| FACES[race as usize].split("\n\n").next().unwrap();
    assert_apart(Race::ALL.map(|race| coloured(race, head(race))));
}

#[test]
fn a_human_s_face_is_whole_and_its_red_eye_never_shuts() {
    let art = Art::standard();
    let palette = Who::Human.palette(&art);
    let pictures: Vec<_> = HUMAN.split("\n\n").collect();
    let sizes = [(48, 48), (48, 10)];
    assert_eq!(pictures.len(), sizes.len());
    for (picture, (width, height)) in pictures.iter().zip(sizes) {
        assert_eq!(picture.lines().count(), height);
        assert!(picture.lines().all(|row| row.len() == width));
        for letter in picture.chars().filter(|it| !['\n', CLEAR].contains(it)) {
            assert!(palette.iter().any(|(it, _)| *it == letter), "{letter}");
        }
    }
    let red = palette.iter().find(|(it, _)| *it == 'x').unwrap().1;
    assert_eq!(red, art.human.lens.into());
    assert!(pictures[0].contains('x'));
    let heads = pictures[0].lines().skip(EYES);
    for (head, patch) in heads.zip(pictures[1].lines()) {
        let mut pairs = head.chars().zip(patch.chars());
        assert!(pairs.all(|(it, over)| over == CLEAR || it != 'x' && it != CLEAR));
    }
}

#[test]
fn every_face_is_whole_and_in_its_race_s_colours() {
    let size = |picture: &str| {
        let width = picture.lines().next().unwrap().len();
        assert!(picture.lines().all(|row| row.len() == width));
        (width, picture.lines().count())
    };
    for race in Race::ALL {
        let pictures: Vec<_> = FACES[race as usize].split("\n\n").collect();
        let sizes: Vec<_> = pictures.iter().map(|picture| size(picture)).collect();
        assert_eq!(sizes, [(48, 48), (48, 10), (48, 14), (48, 48)], "{race:?}");
        for picture in &pictures {
            let clear = picture.matches(CLEAR).count();
            let pixels = coloured(race, picture);
            let bare = pixels.iter().filter(|pixel| pixel.is_none()).count();
            assert_eq!(bare, clear, "{race:?} has a colour for every part");
            assert!(clear < pixels.len());
        }
        // Shut eyes and an open mouth go over either head, and never beside it. Ears
        // that go back leave both alone.
        let [head, eyes, mouth, back] = pictures[..] else {
            panic!("{race:?}")
        };
        assert_ne!(head, back);
        for (top, over) in [(EYES, eyes), (MOUTH, mouth)] {
            for (row, patch) in over.lines().enumerate() {
                let under = [head, back].map(|it| it.lines().nth(top + row).unwrap());
                let painted = patch.match_indices(|letter| letter != CLEAR);
                for (at, _) in painted {
                    let [up, back] = under.map(|row| &row[at..=at]);
                    assert!(up != "." && up == back, "{race:?} at {at}, {}", top + row);
                }
            }
        }
    }
}

#[test]
fn the_vet_does_an_arm_and_an_eye_then_the_legs_then_the_others() {
    let art = Art::standard();
    for frame in [HUMAN_WALK, HUMAN_OUTSIDE].concat() {
        for size in [SpriteSize::Half, SpriteSize::Full] {
            let rows = size.rows(frame);
            let looks = [0, 1, 2, 3].map(|upgrades| {
                let palette = human_palette(&art, 0, Some(Good::Alloy), upgrades);
                painted(&palette, &rows.concat())
            });
            let width = rows[0].len();
            for (visit, two) in looks.windows(2).enumerate() {
                let changed = (0..two[0].len()).filter(|at| two[0][*at] != two[1][*at]);
                let is_low: Vec<_> = changed
                    .map(|at| 4 * (at / width) >= 3 * rows.len())
                    .collect();
                let are_legs = visit == 1;
                assert!(!is_low.is_empty(), "{size:?}, {visit}: {frame}");
                assert!(
                    is_low.iter().all(|low| *low == are_legs),
                    "{visit}: {frame}"
                );
            }
            let red = |look: &[_]| {
                look.iter()
                    .filter(|it| **it == Some(art.human.lens.into()))
                    .count()
            };
            assert_eq!(red(&looks[3]), 2 * red(&looks[1]), "{size:?}: {frame}");
        }
    }
}

#[test]
fn every_job_has_a_hat_and_nobody_wears_one_without_a_job() {
    let art = Art::standard();
    let on = |job, part| {
        let palette = human_palette(&art, 0, job, 0);
        let found = palette.iter().find(|(own, _)| *own == part);
        found.map(|(_, colour)| *colour)
    };
    let hair = Some(Color::from(art.human.looks[0].hair));
    assert_eq!(
        ['o', 'i', 'b'].map(|part| on(None, part)),
        [hair, hair, None]
    );
    let hats = Good::ALL.map(|job| ['o', 'i', 'b'].map(|part| on(Some(job), part)));
    for (at, hat) in hats.iter().enumerate() {
        assert_ne!(hat[0], hair);
        assert!(!hats[at + 1..].contains(hat), "each its own");
    }
    // A part of every hat, and the lamp, are left in a small window.
    for frames in [HUMAN_WALK, HUMAN_OUTSIDE] {
        let small = frames.map(|art| SpriteSize::Half.rows(art).concat());
        assert!(
            small
                .iter()
                .all(|rows| rows.contains('o') && rows.contains('i'))
        );
    }
}

#[test]
fn no_two_humans_in_a_row_look_alike() {
    let looks = Art::standard().human.looks;
    assert_eq!(looks.len(), 6, "the base has a letter for each");
    for (at, look) in looks.iter().enumerate() {
        let next = &looks[(at + 1) % looks.len()];
        assert!(look.hair != next.hair && look.skin != next.skin);
    }
}
