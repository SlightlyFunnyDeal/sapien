//! What happens on one world alone, and what is turned round on the Desert and in the
//! Penal colony.

use super::cast::cast;
use super::scenes::{TICKS, covered, happen, tones_on};
use super::worlds::launch_on;
use super::*;
use crate::game::scenes::cast::Actor;
use crate::sim::{ColonyEvent, Happening, Haul, Uprising, UprisingStage};

/// A game on this world with everybody's first plots at work, whose clock stands
/// still.
pub fn held_on(world: WorldId, size: TerminalSize) -> App {
    held_by(Rules::standard(), world, size)
}

fn held_by(rules: Rules, world: WorldId, size: TerminalSize) -> App {
    let mut app = title_app(rules, Duration::ZERO, size, 7);
    launch_on(world, &mut app);
    land(&mut app);
    leave_table(&mut app);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    app.update();
    app
}

/// Shows its map `gone` percent through a scene that struck these plots.
fn show(app: &mut App, event: ColonyEvent, struck: &[PlotId], gone: u16) {
    let struck = struck.to_vec();
    app.world_mut().resource_mut::<Play>().stage(|view| {
        for plot in &struck {
            let plot = &mut view.colony.plots[usize::from(plot.0)];
            let mut human = Worker::new(Good::Alloy);
            human.is_buried = event == ColonyEvent::Sandstorm;
            (plot.owner, plot.human) = (Some(SEAT), Some(human));
        }
        happen(view, Happening { event, struck }, gone);
    });
    app.update();
}

/// How much of each plot has one of these colours, in percent.
fn everywhere(app: &App, tone: [Color; 2]) -> Vec<usize> {
    PlotId::all()
        .map(|plot| covered(app, (plot.column(), plot.row()), tone))
        .collect()
}

#[test]
fn sand_blows_over_everything_from_the_left_and_leaves_two_dunes() {
    let sand = tones_on(WorldId::Desert, ['s', 't']);
    let dune = Art::standard().dune.into_iter().map(|(_, ink)| ink.into());
    let dune: Vec<Color> = dune.collect();
    let struck = [PlotId::at(3, 1), PlotId::at(6, 3)];
    for size in [SMALLEST, LARGE] {
        let mut app = held_on(WorldId::Desert, size);
        let mut at = |gone| {
            show(&mut app, ColonyEvent::Sandstorm, &struck, gone);
            let dunes = everywhere(&app, [dune[0], dune[1]]);
            (everywhere(&app, sand), dunes)
        };
        let ends = |sand: &[usize]| [0, 8].map(|column| sand[2 * 9 + column] > 40);
        assert_eq!(at(0).0.iter().max(), Some(&0));
        assert_eq!(ends(&at(15).0), [true, false]);
        let (thick, early) = at(40);
        assert!(thick.iter().all(|covered| *covered > 25), "{thick:?}");
        assert_eq!(early.iter().max(), Some(&0), "not before it is thick");
        assert_eq!(ends(&at(70).0), [false, true]);
        for gone in [92, TICKS] {
            let (sand, dunes) = at(gone);
            assert_eq!(sand.iter().max(), Some(&0));
            for (plot, covered) in PlotId::all().zip(dunes) {
                assert_eq!(covered > 40, struck.contains(&plot), "{plot:?}");
            }
        }
    }
}

/// A creeper's leaves and its stem, and lava that glows, that is hot, and its crust.
fn covers() -> [Color; 5] {
    let all = Art::standard().cover.into_iter().map(|(_, ink)| ink.into());
    all.collect::<Vec<_>>().try_into().unwrap()
}

#[test]
fn creepers_come_in_over_the_whole_map_and_stay_on_power_plots_alone() {
    let [leaves, stem, ..] = covers();
    let brown = tones_on(WorldId::Jungle, ['N', 'O']);
    let struck = [PlotId::at(1, 1), PlotId::at(4, 3)];
    for size in [SMALLEST, LARGE] {
        let mut app = held_on(WorldId::Jungle, size);
        let port = usize::from(view(&app).colony.port.0);
        let mut at = |gone| {
            show(&mut app, ColonyEvent::Overgrowth, &struck, gone);
            assert_eq!(pixel_on(&app, struck[0], (8, 0)), suit(0), "its outline");
            (everywhere(&app, [leaves, stem]), everywhere(&app, brown))
        };
        // The base has some on its domes at any time.
        let is_bare = |(plot, covered): (usize, &usize)| *covered == 0 || plot == port;
        assert!(at(0).0.iter().enumerate().all(is_bare));
        let early = at(12).0;
        let edges = [(4, 0), (4, 4), (0, 2), (8, 2)].map(|(column, row)| early[row * 9 + column]);
        assert!(edges.iter().all(|covered| *covered > 0), "{edges:?}");
        assert_eq!(early[2 * 9 + 4], 0, "not in the middle yet");
        let full = at(50).0;
        assert!(full.iter().all(|covered| *covered > 25));
        let (green, brown) = at(65);
        for plot in PlotId::all().filter(|it| usize::from(it.0) != port) {
            let at = usize::from(plot.0);
            let stays = struck.contains(&plot);
            assert_eq!((green[at] > 0, brown[at] > 0), (stays, !stays), "{plot:?}");
        }
        for gone in [85, TICKS] {
            let (green, brown) = at(gone);
            assert_eq!(brown.iter().max(), Some(&0));
            for plot in PlotId::all().filter(|it| usize::from(it.0) != port) {
                let covered = green[usize::from(plot.0)];
                let is_thick = covered > full[usize::from(plot.0)] + 10;
                assert_eq!(is_thick, struck.contains(&plot), "{plot:?}");
            }
        }
    }
}

#[test]
fn lava_wells_up_out_of_a_crack_and_cools_on_its_plots_alone() {
    let [.., glow, hot, crust] = covers();
    let struck = [2, 3, 4].map(|column| PlotId::at(column, 3));
    for size in [SMALLEST, LARGE] {
        let mut app = held_on(WorldId::Volcanic, size);
        let port = view(&app).colony.port;
        let mut at = |gone| {
            show(&mut app, ColonyEvent::Eruption, &struck, gone);
            assert_eq!(pixel_on(&app, struck[1], (8, 0)), suit(0), "its outline");
            let all = [[glow, hot], [crust; 2]].map(|tone| everywhere(&app, tone));
            // The base stands in a crater at any time.
            for plot in PlotId::all().filter(|it| !struck.contains(it) && *it != port) {
                let covered = all.each_ref().map(|it| it[usize::from(plot.0)]);
                assert_eq!(covered, [0, 0], "{plot:?}");
            }
            all.map(|it| struck.map(|plot| it[usize::from(plot.0)]))
        };
        assert_eq!(at(0), [[0; 3]; 2]);
        let [first, _, last] = at(10)[0];
        assert!(
            (1..20).contains(&first) && last == 0,
            "a crack from the left"
        );
        assert!(at(25)[0].iter().all(|covered| (1..40).contains(covered)));
        assert_eq!(at(70), [[100; 3], [0; 3]]);
        let [lava, crust] = at(TICKS);
        assert!(crust.iter().all(|covered| *covered > 60), "{crust:?}");
        assert!(lava.iter().all(|covered| *covered > 0), "a few seams glow");
    }
}

/// Whether the gate in the wall is shut, by what is halfway down it.
fn is_shut(app: &App) -> bool {
    let gate = Art::standard();
    let gate = gate.port.iter().find(|(ink, _)| *ink == 'k').unwrap().1;
    let port = view(app).colony.port;
    pixel_on(app, port, (15, 10)) == gate.into()
}

#[test]
fn the_gate_opens_and_a_light_goes_over_the_map_once() {
    let light = tones_on(WorldId::PenalColony, ['W', 'X']);
    for size in [SMALLEST, LARGE] {
        let mut app = held_on(WorldId::PenalColony, size);
        let mut seen = vec![vec![]; 45];
        for gone in 0..=TICKS {
            show(&mut app, ColonyEvent::Jailbreak, &[], gone);
            assert!(gone > 4 || is_shut(&app), "at {gone}");
            assert!(gone < 10 || !is_shut(&app), "at {gone}");
            let lit = everywhere(&app, light);
            for (seen, covered) in seen.iter_mut().zip(lit) {
                seen.push(covered > 0);
            }
        }
        assert!(seen.iter().any(|seen| seen[75]), "it takes its time");
        let port = usize::from(view(&app).colony.port.0);
        for (plot, seen) in seen.iter().enumerate().filter(|(at, _)| *at != port) {
            assert!(!seen[0] && !seen[usize::from(TICKS)]);
            let times = seen.windows(2).filter(|two| two[0] != two[1]).count();
            assert_eq!(times, 2, "it comes and goes once on {plot}");
        }
        // The gate stays open while they are hunted.
        app.world_mut().resource_mut::<Play>().stage(|view| {
            view.phase = Phase::Uprising(Uprising {
                stage: UprisingStage::Outbreak(9),
                loose: vec![],
                hauls: <[Haul; SEATS]>::default(),
            });
        });
        app.update();
        assert!(!is_shut(&app));
        app.world_mut().resource_mut::<Play>().stage(|view| {
            view.colony.happening = None;
        });
        app.update();
        assert!(is_shut(&app), "and is shut in the next round");
    }
}

#[test]
fn a_blight_without_crops_comes_from_the_far_side_of_a_base_at_an_edge() {
    for world in [WorldId::Desert, WorldId::PenalColony] {
        let withered = tones_on(world, ['P', 'Q']);
        let mut app = held_on(world, SMALLEST);
        let port = view(&app).colony.port;
        let mut row = |gone| {
            show(&mut app, ColonyEvent::CropBlight, &[], gone);
            let row = everywhere(&app, withered);
            let row = &row[usize::from(port.row()) * 9..][..9];
            let mut row: Vec<_> = row.iter().map(|covered| *covered > 90).collect();
            if port.column() == 0 {
                row.reverse();
            }
            row
        };
        let (half, whole) = (row(25), row(50));
        assert!(half[0] && !half[7], "{half:?}");
        assert_eq!(whole.iter().filter(|it| **it).count(), 8);
        assert!(!whole[8], "not the base");
        assert!(!row(76).contains(&true));
    }
}

#[test]
fn the_line_about_the_gate_says_nobody_has_noticed_when_nobody_leaves() {
    let mut app = held_on(WorldId::PenalColony, SMALLEST);
    for (at_work, line) in [
        (0, "the gate is open. Nobody has noticed."),
        (1, "the gate is open. Nobody has noticed."),
        (
            2,
            "the gate is open. Some of the humans at work have noticed.",
        ),
    ] {
        let mut free = PlotId::all().filter(|plot| *plot != view(&app).colony.port);
        let struck: Vec<_> = free.by_ref().take(at_work).collect();
        app.world_mut().resource_mut::<Play>().stage(|view| {
            for plot in &mut view.colony.plots {
                plot.human = None;
            }
        });
        show(&mut app, ColonyEvent::Jailbreak, &struck, 50);
        let frame = composed_frame(&app);
        assert!(frame.contains(line), "{at_work} at work: {frame}");
    }
}

#[test]
fn frost_comes_in_over_the_whole_map_and_stays_where_it_is_cold() {
    let frost = tones_on(WorldId::IceMoon, ['F', 'J']);
    let numb = tones_on(WorldId::IceMoon, ['K', 'K']);
    let struck = [PlotId::at(0, 0), PlotId::at(4, 2)];
    for size in [SMALLEST, LARGE] {
        let mut app = held_on(WorldId::IceMoon, size);
        app.world_mut().resource_mut::<Play>().stage(|view| {
            // The one vent there is warms neither of them, and somebody works beside it.
            for plot in &mut view.colony.plots {
                (plot.owner, plot.human) = (None, None);
                plot.terrain = plot.terrain.map(|_| Terrain::Flat);
            }
            view.colony.plots[8].terrain = Some(Terrain::Fertile);
            let warm = &mut view.colony.plots[7];
            (warm.owner, warm.human) = (Some(SEAT), Some(Worker::new(Good::Alloy)));
        });
        let port = usize::from(view(&app).colony.port.0);
        let mut at = |gone| {
            show(&mut app, ColonyEvent::DeepFreeze, &struck, gone);
            assert_eq!(pixel_on(&app, struck[0], (8, 0)), suit(0), "its outline");
            (everywhere(&app, frost), everywhere(&app, numb))
        };
        let (none, icons) = at(0);
        assert_eq!(
            (none.iter().max(), icons.iter().max()),
            (Some(&0), Some(&0))
        );
        let early = at(12).0;
        assert!(early[4] > 0 && early[2 * 9] > 0, "from the edges");
        assert_eq!(early[2 * 9 + 4], 0, "not in the middle yet");
        let (full, icons) = at(51);
        for (plot, covered) in full.iter().enumerate().filter(|(at, _)| *at != port) {
            assert!(*covered > 50, "{plot}: {covered}");
        }
        assert!(icons[0] > 0 && icons[7] > 0, "every icon is under it");
        for gone in [85, TICKS] {
            let (left, icons) = at(gone);
            for plot in PlotId::all() {
                let at = usize::from(plot.0);
                let stays = struck.contains(&plot);
                assert_eq!((left[at] > 50, left[at] > 0), (stays, stays), "{plot:?}");
                assert_eq!(icons[at] > 0, stays, "{plot:?}");
            }
        }
    }
}

#[test]
fn a_rock_comes_in_and_leaves_a_hole_and_dust_on_the_plots_round_it() {
    let dust = tones_on(WorldId::AsteroidBelt, ['F', 'H']);
    let nepeta = [Color::from(Art::standard().jobs[Good::Nepeta as usize].colour); 2];
    let hit = PlotId::at(3, 1);
    let round = PlotId::all().filter(|plot| hit.steps_to(*plot) == 1);
    let struck: Vec<_> = [hit].into_iter().chain(round).collect();
    for size in [SMALLEST, LARGE] {
        let mut app = held_on(WorldId::AsteroidBelt, size);
        app.world_mut().resource_mut::<Play>().stage(|view| {
            for plot in &mut view.colony.plots {
                (plot.owner, plot.human) = (None, None);
            }
            let plot = &mut view.colony.plots[usize::from(hit.0)];
            (plot.owner, plot.human) = (Some(SEAT), Some(Worker::new(Good::Rations)));
        });
        for (gone, count) in [(0, 0), (12, 1), (27, 8), (60, 0), (TICKS, 0)] {
            show(&mut app, ColonyEvent::Collision, &struck, gone);
            assert_eq!(cast(&mut app), count, "after {gone}");
            assert_eq!(pixel_on(&app, hit, (8, 0)), suit(0), "its outline");
            let is_over = gone >= 60;
            let covered = everywhere(&app, dust);
            for plot in PlotId::all() {
                let is_dusty = covered[usize::from(plot.0)] > 40;
                assert_eq!(is_dusty, is_over && struck.contains(&plot), "{plot:?}");
            }
            let seen = everywhere(&app, nepeta);
            let at: Vec<_> = PlotId::all()
                .filter(|plot| seen[usize::from(plot.0)] > 0)
                .collect();
            assert_eq!(at, if is_over { vec![hit] } else { Vec::new() });
        }
        show(&mut app, ColonyEvent::Collision, &[], 20);
        assert_eq!(cast(&mut app), 1, "it goes by");
        show(&mut app, ColonyEvent::Collision, &[], 40);
        assert_eq!(cast(&mut app), 0);
        assert_eq!(everywhere(&app, dust).iter().max(), Some(&0));
    }
}

#[test]
fn the_hole_a_rock_leaves_is_empty_where_there_is_no_nepeta() {
    let nepeta = [Color::from(Art::standard().jobs[Good::Nepeta as usize].colour); 2];
    let hit = PlotId::at(3, 1);
    let shown = |has_nepeta| {
        let rules = Rules {
            has_nepeta,
            ..Rules::standard()
        };
        let mut app = held_by(rules, WorldId::AsteroidBelt, SMALLEST);
        show(&mut app, ColonyEvent::Collision, &[hit], 60);
        everywhere(&app, nepeta)[usize::from(hit.0)]
    };
    assert_eq!((shown(true) > 0, shown(false)), (true, 0));
}

#[test]
fn a_rock_comes_from_the_side_with_more_room() {
    let mut app = held_on(WorldId::AsteroidBelt, SMALLEST);
    for (column, is_from_left) in [(1, false), (7, true)] {
        show(
            &mut app,
            ColonyEvent::Collision,
            &[PlotId::at(column, 2)],
            12,
        );
        let mut actors = app.world_mut().query::<(&Actor, &PixelBlock, &Transform)>();
        let rock = actors
            .iter(app.world())
            .find(|(_, sprite, _)| !sprite.rows.is_empty());
        let place = rock.unwrap().2.translation.x;
        // Halfway there, counted from the middle of the map.
        let hit = f32::from(column) * 16.0 + 8.0 - 72.0;
        assert_eq!(place < hit, is_from_left, "{place} on its way to {hit}");
    }
}
