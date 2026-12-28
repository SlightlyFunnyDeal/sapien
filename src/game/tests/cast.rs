//! Who comes on for an event: the raiders, the shuttle, the union and those on
//! holiday.

use super::look::shows;
use super::scenes::{TICKS, held, show};
use super::*;
use crate::game::layout::{COLONY, PORT as INSIDE};
use crate::game::play::pixels;
use crate::game::scenes::Scene;
use crate::game::scenes::acts::{Looks, Part, Props, parts};
use crate::game::scenes::cast::Actor;
use crate::sim::{CORRIDOR, ColonyEvent, Doors, Happening, Room, SUBPIXELS, VIEW_WIDTH};
use plurimus::bevy_camera::visibility::RenderLayers;

const PORT: PlotId = PlotId(22);
const BASE: (f32, f32) = (72.0, 40.0);
/// A base at the right edge, and one in the corner at the left.
const EDGES: [PlotId; 2] = [PlotId(26), PlotId(36)];

fn props(alloy: i32, (depot, refilled): (i32, i32), at_work: usize) -> Props {
    let worker = |index| (index, Worker::new(Good::ALL[index % 4]));
    Props {
        port: PORT,
        alloy,
        depot,
        refilled,
        workers: (0..at_work).map(worker).collect(),
    }
}

/// Everything on at each thousandth of a scene.
fn play_out(event: ColonyEvent, props: &Props) -> Vec<Vec<Part>> {
    let struck = Vec::new();
    let happening = Happening { event, struck };
    let at = |done: u16| Scene {
        happening: &happening,
        has_nepeta: true,
        done: f32::from(done) / 1000.0,
    };
    (0..1000).map(|done| parts(at(done), props)).collect()
}

fn count(parts: &[Part], is_so: impl Fn(Looks) -> bool) -> usize {
    parts.iter().filter(|part| is_so(part.looks)).count()
}

/// How many times something of a kind comes on.
fn entries(scene: &[Vec<Part>], is_so: impl Fn(Looks) -> bool + Copy) -> usize {
    let on = scene.iter().map(|parts| count(parts, is_so));
    let on: Vec<_> = std::iter::once(0).chain(on).collect();
    on.windows(2).map(|two| two[1].saturating_sub(two[0])).sum()
}

const fn is_human(looks: Looks) -> bool {
    matches!(looks, Looks::Outside(..) | Looks::Inside(..))
}

/// Whether someone with their middle here is off the map.
fn is_off(part: &Part) -> bool {
    !(-8.0..=152.0).contains(&part.feet.0)
}

#[test]
fn raiders_leave_with_a_crate_for_each_alloy_they_find() {
    let is_crate = |looks| looks == Looks::Crate;
    for (alloy, crates) in [(0, 0), (1, 1), (4, 4), (12, 6)] {
        let scene = play_out(ColonyEvent::RaiderFleet, &props(alloy, (0, 0), 3));
        assert_eq!(entries(&scene, is_crate), crates);
        assert!(
            scene
                .iter()
                .all(|parts| count(parts, |it| it == Looks::Raider) == 3)
        );
        for moment in [&scene[0], &scene[999]] {
            assert!(moment.iter().all(is_off), "{moment:?}");
        }
        // They fly over what they take.
        let over = scene.iter().map(|parts| &parts[parts.len() - 3..]);
        assert!(over.flatten().all(|part| part.looks == Looks::Raider));
        // None is under way when the ships are.
        for moment in scene[..300].iter().chain(&scene[730..]) {
            assert_eq!(count(moment, is_crate), 0);
        }
        assert!(scene[500].iter().all(|part| !is_off(part)));
    }
}

#[test]
fn raiders_stop_in_sight_of_a_base_in_any_row() {
    for row in 0..5 {
        let port = PlotId::at(4, row);
        let props = Props {
            port,
            ..props(12, (0, 0), 3)
        };
        let raid = play_out(ColonyEvent::RaiderFleet, &props).swap_remove(500);
        for ship in raid.iter().filter(|part| part.looks == Looks::Raider) {
            // A ship is 10 high and stands on its feet.
            assert!(
                (10.0..=80.0).contains(&ship.feet.1),
                "{ship:?} in row {row}"
            );
            let away = (ship.feet.1 - pixels(port.middle()).1).abs();
            assert!(away > 8.0, "it hides the base: {ship:?}");
        }
    }
}

#[test]
fn at_an_edge_everything_is_on_the_side_that_is_free() {
    for port in EDGES {
        let is_left = port.column() > 0;
        let base = pixels(port.middle()).0;
        let at = |event, moment: usize| {
            let props = Props {
                port,
                ..props(12, (5, 12), 8)
            };
            play_out(event, &props).swap_remove(moment)
        };
        let is_seen = |part: &Part| (8.0..=136.0).contains(&part.feet.0);
        let is_free =
            |part: &Part| (part.feet.0 < base) == is_left && (part.feet.0 > base) != is_left;
        let raid = at(ColonyEvent::RaiderFleet, 500);
        assert!(raid.iter().all(is_seen), "{raid:?}");
        assert_eq!(count(&raid, |looks| looks == Looks::Raider), 3);
        let ship = |moment| *at(ColonyEvent::SupplyShuttle, moment).last().unwrap();
        assert!(is_seen(&ship(500)) && is_free(&ship(500)));
        // It comes from that side and leaves there, nose first.
        for (moment, is_turned) in [(0, is_left), (999, !is_left)] {
            assert!(is_off(&ship(moment)) && is_free(&ship(moment)));
            assert_eq!(ship(moment).is_turned, is_turned);
        }
        let landed = at(ColonyEvent::SupplyShuttle, 500);
        let mut arrivals = landed.iter().filter(|part| is_human(part.looks));
        assert!(arrivals.clone().count() > 0);
        assert!(
            arrivals.all(|part| part.is_turned != is_left),
            "towards the base"
        );
        let march = at(ColonyEvent::UnionDrive, 999);
        assert!(march.iter().all(|part| is_free(part) && !is_off(part)));
        let start = at(ColonyEvent::UnionDrive, 0);
        let mut marchers = start.iter().filter(|part| is_human(part.looks));
        assert!(marchers.all(|part| is_off(part) && is_free(part) && part.is_turned != is_left));
        let holiday = at(ColonyEvent::HumanHoliday, 0);
        let mut late = holiday.iter().filter(|part| part.is_walking);
        assert!(late.all(|part| is_off(part) && (part.feet.0 < 72.0) == is_left));
    }
}

#[test]
fn the_shuttle_brings_as_many_humans_as_the_depot_gained() {
    for (depot, refilled, humans) in [(5, 12, 7), (9, 12, 3), (0, 12, 7), (12, 12, 0)] {
        let scene = play_out(ColonyEvent::SupplyShuttle, &props(4, (depot, refilled), 3));
        assert_eq!(entries(&scene, is_human), humans);
        assert!(
            scene
                .iter()
                .all(|parts| count(parts, |it| it == Looks::Ship) == 1)
        );
        assert!(scene[0].iter().all(is_off) && is_off(scene[999].last().unwrap()));
        let ship = scene[500].last().unwrap();
        assert_eq!(ship.looks, Looks::Ship, "over everyone");
        let near = |part: &&Part| is_human(part.looks);
        for human in scene.iter().flatten().filter(near) {
            assert!((BASE.0..=ship.feet.0).contains(&human.feet.0));
        }
    }
}

#[test]
fn the_union_marches_up_to_the_base_with_a_sign_for_every_second_one() {
    let is_sign = |looks| looks == Looks::Sign;
    for (at_work, humans, signs) in [(1, 1, 1), (5, 5, 3), (20, 8, 4), (0, 0, 1)] {
        let scene = play_out(ColonyEvent::UnionDrive, &props(4, (5, 5), at_work));
        let last = &scene[999];
        assert_eq!(
            (count(last, is_human), count(last, is_sign)),
            (humans, signs)
        );
        assert!(
            last.iter()
                .all(|part| !part.is_walking && part.feet.0 < BASE.0)
        );
        assert!(last.iter().all(|part| !is_off(part)));
        let start = scene[0].iter().filter(|part| is_human(part.looks));
        assert!(start.into_iter().all(is_off));
    }
}

#[test]
fn those_on_holiday_end_up_at_the_bar_or_wait_outside_it() {
    for port in [PORT, EDGES[0], EDGES[1]] {
        end_up_at_the_bar(port);
    }
}

fn end_up_at_the_bar(port: PlotId) {
    let bar = Room::MilkBar.area();
    // What stands along the back wall is 8 of the rules' pixels deep.
    let counter = (bar.bottom() - 8) as f32;
    for (at_work, inside) in [(0, 0), (2, 2), (7, 7), (30, 7)] {
        let props_there = Props {
            port,
            ..props(4, (5, 5), at_work)
        };
        let scene = play_out(ColonyEvent::HumanHoliday, &props_there);
        let last = &scene[999];
        assert_eq!(count(last, is_human), at_work.min(11));
        let wall = VIEW_WIDTH as f32 - Doors::WALL as f32 - 3.5;
        assert!(
            last.iter().all(|part| part.feet.0 < wall),
            "clear of a wall"
        );
        assert_eq!(count(last, |looks| looks == Looks::Mug), inside);
        assert!(last.iter().all(|part| !part.is_walking));
        let at_work = props(0, (0, 0), at_work).workers;
        let is_known = |part: &Part| match part.looks {
            Looks::Inside(face, worker) => worker == Some(at_work[face].1),
            _ => true,
        };
        assert!(last.iter().all(is_known), "in the hat of their job");
        let at_work = at_work.len();
        let is_in = |part: &&Part| {
            let units = |at: f32| (at * SUBPIXELS as f32) as i32;
            let (x, y) = (units(part.feet.0), units(part.feet.1));
            is_human(part.looks) && bar.holds(crate::sim::Position { x, y })
        };
        let guests: Vec<_> = last.iter().filter(is_in).collect();
        assert_eq!(guests.len(), inside);
        assert!(guests.iter().all(|guest| guest.feet.1 <= counter));
        assert_eq!(
            count(&scene[0], is_human),
            at_work.min(3) + at_work.min(11).saturating_sub(3)
        );
        let early = scene[0]
            .iter()
            .filter(|part| is_human(part.looks) && !is_off(part));
        assert_eq!(early.count(), at_work.min(3), "the rest are on their way");
    }
}

#[test]
fn nobody_walks_backwards_or_through_a_wall_to_the_bar() {
    for port in [PORT, EDGES[0], EDGES[1]] {
        walk_to_the_bar(port);
    }
}

fn walk_to_the_bar(port: PlotId) {
    let props = Props {
        port,
        ..props(4, (5, 5), 11)
    };
    let scene = play_out(ColonyEvent::HumanHoliday, &props);
    let find = |parts: &[Part], who: usize| {
        let is_them = |part: &&Part| matches!(part.looks, Looks::Inside(face, _) if face == who);
        *parts.iter().find(is_them).unwrap()
    };
    let (corridor, opening) = (CORRIDOR.bottom() as f32, Room::MilkBar.floor());
    for who in 0..11 {
        for two in scene.windows(2) {
            let [from, to] = [0, 1].map(|at| find(&two[at], who));
            let step = to.feet.0 - from.feet.0;
            if from.is_walking && step.abs() > 0.15 {
                assert_eq!(from.is_turned, step < 0.0, "{who}: {from:?}");
            }
            if (corridor..corridor + 1.0).contains(&from.feet.1) {
                let sides = opening.left as f32..=opening.right() as f32;
                assert!(sides.contains(&from.feet.0), "{who}: {from:?}");
            }
        }
    }
}

/// How many sprites a scene shows where the world is seen.
pub fn cast(app: &mut App) -> usize {
    cast_with(app, |_| true)
}

/// How many of them look like that.
fn cast_with(app: &mut App, is_so: impl Fn(&PixelBlock) -> bool) -> usize {
    let layer = if shows(app, &INSIDE) { INSIDE } else { COLONY };
    let mut actors = app
        .world_mut()
        .query_filtered::<(&PixelBlock, &RenderLayers), With<Actor>>();
    let shown = actors.iter(app.world());
    shown
        .filter(|(sprite, on)| !sprite.rows.is_empty() && **on == layer && is_so(sprite))
        .count()
}

#[test]
fn a_holiday_is_seen_from_inside_the_base_and_then_the_map_is_back() {
    for size in [SMALLEST, LARGE] {
        let mut app = held(size);
        show(&mut app, ColonyEvent::HumanHoliday, &[], 99);
        assert!(shows(&mut app, &INSIDE));
        // The sample map has five at work, all of them at the bar.
        assert_eq!(cast(&mut app), 10);
        // One of them has been to The Vet.
        let steel = ('p', Art::standard().human.steel.into());
        assert_eq!(cast_with(&mut app, |it| it.palette.contains(&steel)), 1);
        if size == SMALLEST {
            assert!(composed_frame(&app).contains("MILK BAR"));
        }
        show(&mut app, ColonyEvent::HumanHoliday, &[], TICKS);
        assert!(!shows(&mut app, &INSIDE));
        assert_eq!(cast(&mut app), 0);
        show(&mut app, ColonyEvent::UnionDrive, &[], 99);
        assert!(!shows(&mut app, &INSIDE));
        assert_eq!(cast(&mut app), 8);
    }
}

#[test]
fn a_scene_knows_what_the_store_and_the_depot_held_before_it() {
    let mut app = held(SMALLEST);
    let store = |app: &mut App, alloy, depot| {
        app.world_mut().resource_mut::<Play>().stage(|view| {
            view.colony.store[Good::Alloy as usize] = alloy;
            view.colony.depot = depot;
        });
    };
    store(&mut app, 2, 9);
    app.update();
    show(&mut app, ColonyEvent::RaiderFleet, &[], 1);
    store(&mut app, 0, 12);
    show(&mut app, ColonyEvent::RaiderFleet, &[], 40);
    assert_eq!(cast(&mut app), 5, "three ships and both crates");
    show(&mut app, ColonyEvent::SupplyShuttle, &[], 46);
    assert_eq!(cast(&mut app), 4, "the ship and three humans");
}
