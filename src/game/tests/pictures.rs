//! The manual's pictures: that they show what the page is about, and the rules' numbers.

use super::disasters::held_on;
use super::scenes::{TICKS, happen, tones_on};
use super::summary::shows;
use super::worlds::{bare, launched_on};
use super::*;
use crate::game::colony::{Map, palette, strip_rows};
use crate::game::letters::{self, Alphabet};
use crate::game::manual::{Page, Topic};
use crate::sim::{ColonyEvent, Happening, Race};

/// The topics on the worlds, and which each shows.
const SHOWN: [(Topic, &[WorldId]); 4] = [
    (Topic::Worlds, &[WorldId::Temperate]),
    (Topic::DesertPenal, &[WorldId::Desert, WorldId::PenalColony]),
    (Topic::JungleLava, &[WorldId::Jungle, WorldId::Volcanic]),
    (
        Topic::IceAsteroid,
        &[WorldId::IceMoon, WorldId::AsteroidBelt],
    ),
];

/// What a disaster leaves on a plot, by the topic that shows it.
fn left(art: &Art) -> [(Topic, Color); 6] {
    let tone = |world, letter| tones_on(world, [letter; 2])[0];
    [
        (Topic::Worlds, tone(WorldId::Temperate, 'R')),
        (Topic::DesertPenal, art.dune[0].1.into()),
        (Topic::JungleLava, art.cover[0].1.into()),
        (Topic::JungleLava, art.cover[4].1.into()),
        (Topic::IceAsteroid, tone(WorldId::IceMoon, 'F')),
        (Topic::IceAsteroid, tone(WorldId::AsteroidBelt, 'F')),
    ]
}

/// Opens the manual at a topic.
fn read(app: &mut App, topic: Topic) {
    let (page, under) = (Page::About(topic), None);
    *app.world_mut().resource_mut::<Open>() = Open::Manual { page, under };
    updates(app, 2);
}

/// How much of the screen is in a colour, in cells, with the manual open at a topic.
fn drawn(app: &mut App, topic: Topic) -> impl Fn(Color) -> usize {
    read(app, topic);
    let shown = composed_buffer(app);
    move |ink| shown.content.iter().filter(|cell| cell.bg == ink).count()
}

#[test]
fn every_world_and_its_disaster_is_shown_whichever_is_played() {
    let art = Art::standard();
    let left = left(&art);
    for size in [SMALLEST, LARGE] {
        // A tenth of a plot's cells.
        let much = if size == SMALLEST { 12 } else { 51 };
        for played in WorldId::ALL {
            let mut app = launched_on(played, size);
            for (topic, worlds) in SHOWN {
                let drawn = drawn(&mut app, topic);
                for (there, ink) in left {
                    assert_eq!(drawn(ink) > much, there == topic, "{ink:?} at {topic:?}");
                }
                // The map round the book has the ground of the world that is played.
                for world in WorldId::ALL.into_iter().filter(|it| *it != played) {
                    let is_shown = drawn(art.field(world).ground.into()) > 0;
                    let is_here = worlds.contains(&world);
                    assert_eq!(is_shown, is_here, "{world:?} at {topic:?}");
                }
            }
        }
    }
}

#[test]
fn an_event_changes_the_plot_of_a_strip_it_strikes_and_no_other() {
    let [fertile, base, flat] = [Some(Terrain::Fertile), None, Some(Terrain::Flat)].map(bare);
    for (world, event, column) in [
        (WorldId::Temperate, ColonyEvent::Flood, 0),
        (WorldId::PenalColony, ColonyEvent::Jailbreak, 1),
        (WorldId::Jungle, ColonyEvent::Overgrowth, 2),
        (WorldId::Volcanic, ColonyEvent::Eruption, 2),
        (WorldId::IceMoon, ColonyEvent::DeepFreeze, 2),
        (WorldId::AsteroidBelt, ColonyEvent::Collision, 2),
    ] {
        for size in [SpriteSize::Half, SpriteSize::Full] {
            let strip = |event| strip_rows(size, world, [fertile, base, flat], event);
            let (before, after) = (strip(None), strip(Some((event, column))));
            let side = before.len();
            for at in 0..3 {
                let plot = |rows: &[String]| {
                    let cut = |row: &String| row[at * side..(at + 1) * side].to_owned();
                    rows.iter().map(cut).collect::<Vec<_>>()
                };
                let is_changed = plot(&before) != plot(&after);
                assert_eq!(is_changed, at == column.into(), "{event:?} at {at}");
            }
        }
    }
}

#[test]
fn a_strip_is_what_the_map_has_of_the_same_plots() {
    let mut power = bare(Some(Terrain::Hills));
    (power.owner, power.human) = (Some(SEAT), Some(Worker::new(Good::Power)));
    let plots = [bare(Some(Terrain::Fertile)), bare(None), power];
    for (world, event, column) in [
        (WorldId::Temperate, ColonyEvent::Flood, 0),
        (WorldId::Desert, ColonyEvent::SupplyShuttle, 0),
        (WorldId::PenalColony, ColonyEvent::Jailbreak, 1),
        (WorldId::Jungle, ColonyEvent::Overgrowth, 2),
        (WorldId::Volcanic, ColonyEvent::Eruption, 2),
        (WorldId::IceMoon, ColonyEvent::DeepFreeze, 2),
        (WorldId::AsteroidBelt, ColonyEvent::Collision, 2),
    ] {
        for (size, window) in [(SpriteSize::Half, SMALLEST), (SpriteSize::Full, LARGE)] {
            let mut app = held_on(world, window);
            app.world_mut().resource_mut::<Play>().stage(|view| {
                view.colony.plots.fill(bare(Some(Terrain::Flat)));
                view.colony.plots[..3].copy_from_slice(&plots);
                // Without a vent below, ice comes in from there, which a strip has not.
                view.colony.plots[usize::from(PlotId::at(0, 1).0)] = plots[0];
                view.colony.port = PlotId::at(1, 0);
                let struck = vec![PlotId::at(column, 0)];
                happen(view, Happening { event, struck }, TICKS);
            });
            app.update();
            let strip = strip_rows(size, world, plots, Some((event, column)));
            let mut maps = app.world_mut().query_filtered::<&PixelBlock, With<Map>>();
            let map = maps.iter(app.world()).next().unwrap();
            for (row, own) in strip.iter().zip(&map.rows) {
                assert_eq!(*row, own[..row.len()], "{event:?} in {window:?}");
            }
        }
    }
}

#[test]
fn the_page_on_soup_has_two_bowls_on_plots_and_one_beside_them() {
    for (size, wide) in [(SMALLEST, 3), (LARGE, 6)] {
        let mut app = title_app(Rules::standard(), Duration::ZERO, size, 7);
        let soup: Color = Art::standard().bowl[1].1.into();
        let mut seen = |topic| {
            read(&mut app, topic);
            let shown = composed_buffer(&app);
            let cells = shown.content.iter();
            cells.filter(|it| [it.fg, it.bg].contains(&soup)).count()
        };
        assert_eq!(seen(Topic::Soup), 3 * wide, "{size:?}");
        assert_eq!(seen(Topic::Unrest), 0);
    }
}

#[test]
fn a_vent_warms_the_plot_beside_it_in_a_strip_too() {
    let [vent, cold] = [Terrain::Fertile, Terrain::Flat].map(|it| bare(Some(it)));
    let rows = strip_rows(SpriteSize::Half, WorldId::IceMoon, [vent, cold, cold], None);
    let has_thawed = |at: usize| rows.iter().any(|row| row[at * 16..][..16].contains('G'));
    assert_eq!([0, 1, 2].map(has_thawed), [true, true, false]);
}

/// Where a picture begins in the smallest window.
const CORNER: (usize, usize) = (10, 17);

#[test]
fn the_penal_colony_s_gate_stands_open() {
    let (world, plots) = (
        WorldId::PenalColony,
        [None, Some(Terrain::Hills), Some(Terrain::Fertile)],
    );
    let mut app = app();
    read(&mut app, Topic::DesertPenal);
    let inks = palette(&Art::standard(), world);
    let is_shown = |event| {
        let strip = strip_rows(SpriteSize::Half, world, plots.map(bare), event);
        // The second strip, under the world's name.
        let at = (CORNER.0 + 4, CORNER.1 + 32);
        (0..).zip(&strip).all(|(y, row)| {
            (0..).zip(row.chars()).all(|(x, letter)| {
                let ink = inks.iter().find(|(own, _)| *own == letter).unwrap().1;
                pixel(&app, at.0 as u16 + x, at.1 as u16 + y) == ink
            })
        })
    };
    assert!(is_shown(Some((ColonyEvent::Jailbreak, 0))));
    assert!(!is_shown(None), "shut");
}

#[test]
fn each_race_is_in_colour_on_the_page_that_tells_of_it() {
    let mut app = app();
    for (topic, here) in [(Topic::Races, 0..5), (Topic::MoreRaces, 5..9)] {
        read(&mut app, topic);
        for place in 0..Race::ALL.len() {
            // Somewhere on its suit, under the head.
            let (x, y) = (6 + 18 * (place % 3) + 2, 2 + 16 * (place / 3) + 7);
            let colour = pixel(&app, (CORNER.0 + x) as u16, (CORNER.1 + y) as u16);
            let is_grey =
                matches!(colour, Color::Rgb(red, green, blue) if red == green && green == blue);
            assert_eq!(is_grey, !here.contains(&place), "{place} at {topic:?}");
        }
    }
}

#[test]
fn the_land_says_what_it_is_best_for_and_how_much_that_is() {
    let mut rules = Rules::standard();
    let made = &mut rules.production;
    (made.greenhouse, made.flat[1], made.hills[2]) = (Some(7), 8, 9);
    let text = Topic::Land.text((&rules, &rules)).concat();
    for said in ["7 Rations", "8 Power", "9 Alloy", "2 of any", "job makes 1"] {
        assert!(text.contains(said), "{said} in {text}");
    }
    let mut app = ruled_app(rules, Duration::ZERO, SMALLEST, 7);
    let art = Art::standard();
    read(&mut app, Topic::Land);
    for ((x, y), good, units) in [((0, 0), 0, "7"), ((30, 0), 1, "8"), ((0, 25), 2, "9")] {
        let (left, top) = (CORNER.0 + x, CORNER.1 + y);
        let icon = letters::icon(good);
        assert!(shows(
            &app,
            &icon,
            (left + 18, top),
            art.jobs[good].colour.into()
        ));
        let number = Alphabet::Print.rows(units);
        assert!(
            shows(&app, &number, (left + 20, top + 9), art.book.ink.into()),
            "{units}"
        );
    }
}
