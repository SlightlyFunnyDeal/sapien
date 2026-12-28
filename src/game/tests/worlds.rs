//! The worlds on screen: choosing one, and what is different there.

use super::scenes::tones_on;
use super::title::{mark, setting};
use super::*;
use crate::game::art::{BOWL, CRATER, CREEPERS, DUNE, FENCE, OASIS, SPRINGS, VENT};
use crate::game::colony::{GROUND, JOB_INKS, LENS, MARK, palette, plot_rows};
use crate::game::letters::wrapped;
use crate::game::manual::{self, Topic};
use crate::game::menu::Entry;
use crate::game::port::{FLOOR, Stock, WALL, rows};
use crate::game::ship::Ship;
use crate::sim::{CORRIDOR, Doors, VIEW_WIDTH};
use bevy_ecs::prelude::With;

/// A game on this world, chosen in the settings, with the title's keys done.
pub(super) fn launched_on(world: WorldId, size: TerminalSize) -> App {
    let mut app = title_app(Rules::standard(), Duration::ZERO, size, 7);
    launch_on(world, &mut app);
    app
}

/// Begins a game on this world from the title.
pub(super) fn launch_on(world: WorldId, app: &mut App) {
    mark(app, Entry::Settings);
    press_key(app, Key::Enter);
    for _ in 0..world as usize {
        press_key(app, Key::ArrowRight);
    }
    press_key(app, Key::Escape);
    mark(app, Entry::Start);
    launch(app);
    app.update();
}

#[test]
fn the_bottom_line_says_what_is_special_about_the_world_marked() {
    let mut app = setting(SMALLEST);
    for line in [
        "Temperate. A base in the middle, two rivers, and no rules of its own.",
        "Desert. Power plots make 1 more. Little land is Fertile.",
        "Penal colony. Humans cost 40, and are uneasy from the start.",
        "Jungle. Rations plots make 1 more, and Nepeta grows well.",
        "Volcanic. Alloy plots make 1 more.",
        "Ice moon. Plots take 2 Power, and none by a vent.",
        "Asteroid belt. Rations grow in greenhouses, which take 2 Power.",
        "Temperate.",
    ] {
        let frame = composed_frame(&app);
        assert!(frame.contains(line), "{line} in {frame}");
        press_key(&mut app, Key::ArrowRight);
    }
    press_key(&mut app, Key::ArrowDown);
    assert!(!composed_frame(&app).contains("Desert."), "only on its row");
    let rules = Rules::standard();
    for world in WorldId::ALL {
        let line = manual::world(world, &rules);
        assert!(wrapped(&line, LARGE.cols.into()).len() <= 2, "{line}");
        let topics = Topic::ALL.into_iter();
        let told = topics.filter(|topic| topic.text((&rules, &rules)).contains(&line));
        assert_eq!(told.count(), 1, "the manual says it once too: {line}");
    }
}

#[test]
fn a_game_is_on_the_world_chosen_and_so_is_the_next() {
    let art = Art::standard();
    for (world, landing) in WorldId::ALL.into_iter().zip([
        "Landing on Temperate.",
        "Landing in the Desert.",
        "Landing at the Penal colony.",
        "Landing in the Jungle.",
        "Landing on Volcanic.",
        "Landing on the Ice moon.",
        "Landing in the Asteroid belt.",
    ]) {
        let mut app = launched_on(world, SMALLEST);
        assert_eq!(view(&app).colony.world, world);
        assert!(composed_frame(&app).contains(landing));
        for other in WorldId::ALL {
            let ground = art.field(other).ground.into();
            let is_there = (0..144).any(|x| pixel(&app, x, 6) == ground);
            assert_eq!(is_there, other == world, "{world:?} has {other:?}'s ground");
        }
        let price = app.world().resource::<Play>().rules().turn.human_price;
        assert_eq!(
            price,
            if world == WorldId::PenalColony {
                40
            } else {
                80
            }
        );
        app.world_mut().resource_mut::<Play>().start_over();
        assert_eq!(view(&app).colony.world, world, "another game");
    }
}

#[test]
fn a_trader_in_the_base_is_told_which_way_is_out() {
    for (world, way) in WorldId::ALL.into_iter().zip([
        "Both ends of the corridor lead outside.",
        "The left end of the corridor leads outside.",
        "The right end of the corridor leads outside.",
        "Both ends of the corridor lead outside.",
        "Both ends of the corridor lead outside.",
        "Both ends of the corridor lead outside.",
        "Both ends of the corridor lead outside.",
    ]) {
        let mut app = launched_on(world, SMALLEST);
        land(&mut app);
        until_your_turn(&mut app);
        write_key(&mut app, Key::ArrowUp);
        updates(&mut app, 3);
        write_release(&mut app, Key::ArrowUp);
        updates(&mut app, 2);
        let frame = composed_frame(&app);
        assert!(frame.contains(way), "{way} in {frame}");
    }
}

/// A plot of this kind that nobody owns.
pub(super) const fn bare(terrain: Option<Terrain>) -> Plot {
    Plot {
        terrain,
        owner: None,
        human: None,
        produced: 0,
        richness: None,
    }
}

/// It alone, on a world's map.
fn plot(world: WorldId, size: SpriteSize, terrain: Option<Terrain>) -> Vec<String> {
    plot_rows(size, world, (bare(terrain), false), None)
}

/// Whether each solid pixel of a sprite is on these rows with its corner at a place,
/// in `ink` or its own letter.
pub(super) fn has(
    rows: &[String],
    sprite: &[String],
    at: (usize, usize),
    ink: Option<char>,
) -> bool {
    sprite.iter().zip(at.1..).all(|(row, down)| {
        let solid = row.chars().zip(at.0..).filter(|(own, _)| *own != CLEAR);
        let drawn = |across| rows[down].chars().nth(across);
        solid
            .into_iter()
            .all(|(own, across)| drawn(across) == Some(ink.unwrap_or(own)))
    })
}

#[test]
fn fertile_land_is_a_river_s_or_has_a_sprite_of_its_world_s_own() {
    for size in [SpriteSize::Half, SpriteSize::Full] {
        let is_drawn = |world, sprite| {
            let rows = plot(world, size, Some(Terrain::Fertile));
            has(&rows, &size.rows(sprite), (0, 0), Some(MARK))
        };
        assert!(is_drawn(WorldId::Desert, OASIS));
        assert!(!is_drawn(WorldId::Desert, RIVER));
        assert!(is_drawn(WorldId::Volcanic, SPRINGS));
        assert!(!is_drawn(WorldId::Volcanic, OASIS));
        assert!(is_drawn(WorldId::IceMoon, VENT));
        for world in [WorldId::Temperate, WorldId::PenalColony, WorldId::Jungle] {
            assert!(is_drawn(world, RIVER) && !is_drawn(world, OASIS));
        }
    }
}

#[test]
fn only_the_penal_colony_s_base_has_a_wall() {
    for size in [SpriteSize::Half, SpriteSize::Full] {
        for world in WorldId::ALL {
            let rows = plot(world, size, None);
            let is_walled = has(&rows, &size.rows(FENCE), (0, 0), None);
            assert_eq!(is_walled, world == WorldId::PenalColony);
            let gate = rows.iter().filter(|row| row.ends_with('k')).count();
            assert_eq!(gate > 0, is_walled, "on the side that is free");
        }
    }
}

#[test]
fn creepers_and_a_crater_s_edge_are_only_where_they_belong() {
    let own = [(CREEPERS, WorldId::Jungle), (CRATER, WorldId::Volcanic)];
    for size in [SpriteSize::Half, SpriteSize::Full] {
        for (sprite, home) in own {
            for world in WorldId::ALL {
                let is_there = has(&plot(world, size, None), &size.rows(sprite), (0, 0), None);
                assert_eq!(is_there, world == home, "{world:?}");
            }
        }
    }
}

#[test]
fn sand_lies_over_a_buried_plot_inside_its_outline() {
    for size in [SpriteSize::Half, SpriteSize::Full] {
        let drawn = |is_buried| {
            let mut human = Worker::new(Good::Rations);
            human.is_buried = is_buried;
            let plot = Plot {
                owner: Some(SEAT),
                human: Some(human),
                produced: 0,
                ..bare(Some(Terrain::Flat))
            };
            plot_rows(size, WorldId::Desert, (plot, false), Some(Suit::Red))
        };
        let unit = size.factor();
        let sand = size.rows(DUNE);
        assert!(has(&drawn(true), &sand, (unit, 7 * unit), None));
        let is_sand = |ink| ink == 'c' || ink == 'u';
        assert!(!drawn(false).concat().contains(is_sand));
        let icon = |rows: &[String]| rows.concat().matches('A').count();
        assert!(icon(&drawn(true)) > 0, "the top of the icon shows");
        assert!(icon(&drawn(true)) < icon(&drawn(false)));
        let outline = |rows: &[String]| rows.concat().matches('0').count();
        assert_eq!(outline(&drawn(true)), outline(&drawn(false)));
    }
}

#[test]
fn a_bowl_stands_on_the_plot_of_who_had_soup_clear_of_all_else_on_it() {
    let sizes = [SpriteSize::Half, SpriteSize::Full];
    for (world, size) in WorldId::ALL
        .into_iter()
        .flat_map(|id| sizes.map(|it| (id, it)))
    {
        let drawn = |had_soup| {
            let mut human = Worker::new(Good::Power);
            (human.upgrades, human.had_soup) = (3, had_soup);
            let plot = Plot {
                owner: Some(SEAT),
                human: Some(human),
                produced: 7,
                ..bare(Some(Terrain::Flat))
            };
            plot_rows(size, world, (plot, false), Some(Suit::Red))
        };
        let (with, without) = (drawn(true), drawn(false));
        let at = (10 * size.factor(), 6 * size.factor());
        assert!(has(&with, &size.rows(BOWL), at, None), "{world:?} {size:?}");
        assert!(!has(&without, &size.rows(BOWL), at, None));
        // It covers nothing but ground.
        for (with, without) in with.concat().chars().zip(without.concat().chars()) {
            assert!(
                with == without || without == GROUND,
                "{without} is under it"
            );
        }
    }
}

#[test]
fn a_plot_shows_each_visit_to_the_vet_and_every_unit_it_made() {
    for size in [SpriteSize::Half, SpriteSize::Full] {
        let count = |upgrades, produced, letter| {
            let mut human = Worker::new(Good::Power);
            human.upgrades = upgrades;
            let plot = Plot {
                owner: Some(SEAT),
                human: Some(human),
                produced,
                ..bare(Some(Terrain::Flat))
            };
            let rows = plot_rows(size, WorldId::Desert, (plot, false), Some(Suit::Red));
            rows.concat().matches(letter).count() / size.factor().pow(2)
        };
        let lenses = [0, 1, 2, 3].map(|upgrades| count(upgrades, 0, LENS));
        assert_eq!(lenses, [0, 1, 2, 3], "{size:?}");
        // The most that a plot makes, on Desert in a flare, stays off the icon.
        let ink = JOB_INKS[Good::Power as usize];
        assert_eq!(count(3, 15, ink), count(0, 0, ink) + 15, "{size:?}");
    }
}

#[test]
fn each_letter_of_the_map_has_one_colour() {
    let art = Art::standard();
    for world in WorldId::ALL {
        let inks = palette(&art, world);
        for (at, (ink, _)) in inks.iter().enumerate() {
            let is_twice = inks[at + 1..].iter().any(|(other, _)| other == ink);
            assert!(!is_twice, "{ink}");
        }
    }
}

#[test]
fn an_end_of_the_corridor_that_is_shut_is_a_wall() {
    for (size, unit) in [(SMALLEST, 1), (LARGE, 2)] {
        has_walls(&screen_layout(size.cols, size.rows).unwrap(), unit);
    }
}

/// Checks each end of the corridor where a pixel of the rules is so many wide.
fn has_walls(layout: &Layout, unit: usize) {
    let stock = Stock {
        humans: 3,
        human_price: 80,
        outfit_price: 25,
        visit: Some(3),
    };
    let middle = (CORRIDOR.top + CORRIDOR.height / 2) as usize * unit;
    let (thick, width) = (Doors::WALL as usize * unit, VIEW_WIDTH as usize * unit);
    for (west, east) in [(true, true), (true, false), (false, true)] {
        let doors = Doors { west, east };
        let rows = rows(layout, &Rules::standard(), doors, stock);
        let across: Vec<char> = rows[middle].chars().collect();
        let ends = [&across[..thick], &across[width - thick..]];
        for (end, is_open) in ends.into_iter().zip([west, east]) {
            assert_eq!(end.contains(&WALL), !is_open);
            assert_eq!(end.contains(&FLOOR), is_open);
        }
        let outside = |row: &str| (row.starts_with('G'), row.ends_with('G'));
        assert_eq!(outside(&rows[10 * unit]), (west, east), "the yard");
    }
}

#[test]
fn the_ship_flies_nose_first_from_the_far_side() {
    let nose = |app: &mut App| {
        let mut ships = app.world_mut().query_filtered::<&PixelBlock, With<Ship>>();
        ships.single(app.world()).unwrap().mirrored
    };
    for world in WorldId::ALL {
        let mut app = launched_on(world, SMALLEST);
        updates(&mut app, 10);
        assert_eq!(
            nose(&mut app),
            matches!(world, WorldId::Desert | WorldId::AsteroidBelt),
            "down on {world:?}"
        );
        land(&mut app);
        press_key(&mut app, character(' '));
        updates(&mut app, 40);
        assert!(matches!(view(&app).phase, Phase::Departure(_)));
        let leaves_right = matches!(
            world,
            WorldId::PenalColony | WorldId::Jungle | WorldId::IceMoon
        );
        assert_eq!(nose(&mut app), leaves_right, "up from {world:?}");
    }
}

#[test]
fn warm_land_has_thawed_on_the_map_and_wherever_it_is_shown_alone() {
    let [thawed, _] = tones_on(WorldId::IceMoon, ['G', 'M']);
    let ice = Art::standard().field(WorldId::IceMoon).ground.into();
    for size in [SMALLEST, LARGE] {
        let mut app = launched_on(WorldId::IceMoon, size);
        land(&mut app);
        leave_table(&mut app);
        let warm = |app: &App, plot| {
            let play = app.world().resource::<Play>();
            let colony = &play.view().colony;
            colony.is_warm(plot, &play.rules().production)
        };
        let mut seen = [0; 2];
        for plot in PlotId::all().filter(|plot| *plot != view(&app).colony.port) {
            // Clear of the marks on any kind of land, and of the ice over the edge.
            let ground = pixel_on(&app, plot, (4, 8));
            let is_warm = warm(&app, plot);
            assert_eq!(
                (ground == thawed, ground == ice),
                (is_warm, !is_warm),
                "{plot:?}"
            );
            seen[usize::from(is_warm)] += 1;
            let beside = plot.next((1, 0));
            if beside != plot {
                let has_ice = (4..12).any(|y| pixel_on(&app, plot, (15, y)) == ice);
                let is_beside_ice = !is_warm || !warm(&app, beside);
                assert_eq!(has_ice, is_beside_ice, "over the edge of {plot:?}");
            }
        }
        assert!(seen[0] > 10 && seen[1] > 10, "{seen:?}");
    }
    let flat = |is_warm| {
        let plot = (bare(Some(Terrain::Flat)), is_warm);
        let rows = plot_rows(SpriteSize::Half, WorldId::IceMoon, plot, None);
        rows.concat().matches('G').count()
    };
    assert_eq!((flat(false), flat(true)), (0, 16 * 16 - 1));
}

#[test]
fn each_plot_of_the_belt_is_a_rock_of_its_own_with_a_greenhouse_for_rations() {
    let [space, star] = tones_on(WorldId::AsteroidBelt, ['U', 'V']);
    let art = Art::standard();
    let field = art.field(WorldId::AsteroidBelt);
    let rock = [field.ground, field.mark].map(Color::from);
    for size in [SMALLEST, LARGE] {
        let mut app = launched_on(WorldId::AsteroidBelt, size);
        land(&mut app);
        leave_table(&mut app);
        for plot in PlotId::all().filter(|plot| *plot != view(&app).colony.port) {
            assert!(rock.contains(&pixel_on(&app, plot, (6, 7))), "{plot:?}");
            assert!(
                [space, star].contains(&pixel_on(&app, plot, (6, 0))),
                "{plot:?}"
            );
        }
    }
    let house = |world, job| {
        let plot = Plot {
            owner: Some(SEAT),
            human: Some(Worker::new(job)),
            ..bare(Some(Terrain::Hills))
        };
        let rows = plot_rows(SpriteSize::Half, world, (plot, false), Some(Suit::Red));
        rows.concat().contains('q')
    };
    assert!(house(WorldId::AsteroidBelt, Good::Rations));
    assert!(!house(WorldId::AsteroidBelt, Good::Power));
    assert!(!house(WorldId::IceMoon, Good::Rations));
}
