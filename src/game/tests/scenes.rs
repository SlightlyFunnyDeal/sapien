//! The colony's events on screen, each at moments of its own on a map that is
//! always the same.

use super::sale::at_sale;
use super::*;
use crate::game::colony::Map;
use crate::game::scenes::ground::palette;
use crate::sim::{ColonyEvent, Happening, Production};

/// How long the rules give a scene, in ticks.
pub const TICKS: u16 = 100;

/// An app in play whose clock stands still.
pub fn held(size: TerminalSize) -> App {
    let mut app = sized_app(Duration::ZERO, size);
    leave_table(&mut app);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    app
}

/// Shows the sample map `gone` percent through a scene.
pub fn show(app: &mut App, event: ColonyEvent, struck: &[PlotId], gone: u16) {
    let struck = struck.to_vec();
    app.world_mut().resource_mut::<Play>().stage(|view| {
        view.colony.plots = sample_map();
        view.colony.port = PlotId::at(4, 2);
        happen(view, Happening { event, struck }, gone);
    });
    app.update();
}

/// Puts a view `gone` percent through a scene, and in the harvest after it.
pub fn happen(view: &mut View, happening: Happening, gone: u16) {
    view.colony.happening = Some(happening);
    view.phase = if gone < TICKS {
        Phase::Happening {
            scene: TICKS - gone,
            left: 9,
        }
    } else {
        Phase::Production(Production {
            shown: 0,
            left: 9,
            reading: None,
        })
    };
}

/// The colours of the ground and of the marks on it, by the letters of `art.ron`.
fn tones(letters: [char; 2]) -> [Color; 2] {
    tones_on(WorldId::default(), letters)
}

pub fn tones_on(world: WorldId, letters: [char; 2]) -> [Color; 2] {
    let palette = palette(&Art::standard(), world);
    letters.map(|letter| palette.iter().find(|(own, _)| *own == letter).unwrap().1)
}

fn ground() -> [Color; 2] {
    let field = Art::standard().field(WorldId::default()).clone();
    [field.ground.into(), field.mark.into()]
}

/// How much of the ground of the plot in this column and row has one of these
/// colours, in percent.
pub fn covered(app: &App, (column, row): (u8, u8), tone: [Color; 2]) -> usize {
    let (within, all) = (2..15_u16, 13 * 13);
    let places = within
        .clone()
        .flat_map(|y| within.clone().map(move |x| (x, y)));
    let is_so = |at: &(u16, u16)| tone.contains(&pixel_on(app, PlotId::at(column, row), *at));
    places.filter(is_so).count() * 100 / all
}

#[test]
fn a_flare_goes_by_from_the_left_and_power_plots_stay_lit() {
    let (light, lit) = (tones(['W', 'X']), tones(['Y', 'Z']));
    for size in [SMALLEST, LARGE] {
        let mut app = held(size);
        show(&mut app, ColonyEvent::SolarFlare, &[], 35);
        assert!((0..9).any(|column| covered(&app, (column, 2), light) > 10));
        // One plot on Power is behind it and the other not yet.
        assert!(covered(&app, (1, 3), lit) > 50);
        assert_eq!(covered(&app, (8, 1), ground()), 100, "nothing there yet");
        for gone in [75, TICKS] {
            show(&mut app, ColonyEvent::SolarFlare, &[], gone);
            for plot in [(1, 3), (5, 4)] {
                assert!(covered(&app, plot, lit) > 50, "{plot:?}");
            }
            for plot in [(0, 1), (2, 1), (8, 4)] {
                assert_eq!(covered(&app, plot, lit), 0, "{plot:?}");
            }
        }
    }
}

#[test]
fn a_blight_creeps_along_its_row_and_stays_on_what_it_struck() {
    let (blighted, withered) = (tones(['N', 'O']), tones(['P', 'Q']));
    let struck = PlotId::at(2, 1);
    for size in [SMALLEST, LARGE] {
        let mut app = held(size);
        show(&mut app, ColonyEvent::CropBlight, &[struck], 25);
        assert_eq!(covered(&app, (0, 1), withered), 100);
        assert_eq!(covered(&app, (7, 1), withered), 0, "not there yet");
        assert_eq!(covered(&app, (0, 2), withered), 0, "another row");
        for (gone, rest) in [(65, 100), (80, 0), (TICKS, 0)] {
            show(&mut app, ColonyEvent::CropBlight, &[struck], gone);
            assert_eq!(covered(&app, (0, 1), withered), rest, "it recovers");
            assert!(covered(&app, (2, 1), blighted) > 40);
            assert_eq!(covered(&app, (2, 2), blighted), 0, "another row");
        }
        // Its owner's outline and its dots stay, and its icon goes dull.
        assert_eq!(pixel_on(&app, struck, (8, 0)), suit(0));
        let colour = Art::standard().jobs[0].colour.into();
        assert_eq!(pixel_on(&app, struck, (1, 13)), colour);
        let icon = (2..10).flat_map(|y| (2..10).map(move |x| (x, y)));
        for at in icon {
            assert_ne!(pixel_on(&app, struck, at), colour, "{at:?}");
        }
    }
}

#[test]
fn a_blight_without_crops_goes_back_where_it_came_from() {
    let withered = tones(['P', 'Q']);
    let mut app = held(SMALLEST);
    let reach = [0, 50, 62, 76, TICKS].map(|gone| {
        show(&mut app, ColonyEvent::CropBlight, &[], gone);
        (0..9)
            .filter(|column| covered(&app, (*column, 2), withered) > 50)
            .count()
    });
    assert_eq!(reach, [0, 4, 2, 0, 0]);
}

#[test]
fn a_flood_rises_over_its_plots_and_stays() {
    let river: Vec<_> = (0..5).map(|row| PlotId::at(2, row)).collect();
    let water = tones(['R', 'T']);
    for size in [SMALLEST, LARGE] {
        let mut app = held(size);
        let wet = [0, 20, 40, 60, TICKS].map(|gone| {
            show(&mut app, ColonyEvent::Flood, &river, gone);
            covered(&app, (2, 0), water)
        });
        assert!(wet.is_sorted() && wet[1] > wet[0], "{wet:?}");
        assert!((10..40).contains(&wet[0]), "{wet:?}");
        assert_eq!(wet[3..], [100, 100]);
        for beside in [(1, 0), (3, 0)] {
            assert_eq!(covered(&app, beside, water), 0);
        }
        assert_eq!(pixel_on(&app, river[1], (8, 0)), suit(0));
        let crop = Art::standard().jobs[0].colour.into();
        assert!(covered(&app, (2, 1), [crop; 2]) > 0, "its icon is dry");
    }
}

/// The top row and the left column of what is in a plot's icon's colour.
fn icon(app: &App, plot: PlotId, job: Good) -> (u16, u16) {
    let colour = Art::standard().jobs[job as usize].colour.into();
    let side = screen(app).plot;
    let corner = [plot.column(), plot.row()].map(|at| u16::from(at) * side);
    let within = 1..side * 11 / 16;
    let places = within
        .clone()
        .flat_map(|y| within.clone().map(move |x| (x, y)));
    let own: Vec<_> = places
        .filter(|(x, y)| pixel(app, corner[0] + x, corner[1] + y) == colour)
        .collect();
    let top = own.iter().map(|at| at.1).min().unwrap();
    (top, own.iter().map(|at| at.0).min().unwrap())
}

#[test]
fn a_quake_sways_the_map_and_only_ingots_hop() {
    let icons = |app: &App| {
        let alloy = icon(app, PlotId::at(7, 1), Good::Alloy);
        (alloy, icon(app, PlotId::at(6, 3), Good::Nepeta))
    };
    let distinct = |mut places: Vec<u16>| {
        places.sort_unstable();
        places.dedup();
        places
    };
    for (size, hop, aside) in [(SMALLEST, 1, 1), (LARGE, 2, 2), (window(48), 2, 3)] {
        let mut app = held(size);
        let mut at = |gone| {
            show(&mut app, ColonyEvent::GravityQuake, &[], gone);
            icons(&app)
        };
        let still = at(TICKS);
        let (alloy, nepeta) = still;
        let moments: Vec<_> = (0..70).step_by(4).map(&mut at).collect();
        assert_eq!(at(72), still, "over before the scene is");
        assert!(moments.iter().all(|now| now.1.0 == nepeta.0));
        let tops = distinct(moments.iter().map(|now| now.0.0).collect());
        assert_eq!(tops, [alloy.0 - hop, alloy.0]);
        let lefts = distinct(moments.iter().map(|now| now.1.1).collect());
        assert_eq!(lefts, [nepeta.1 - aside, nepeta.1, nepeta.1 + aside]);
    }
}

#[test]
fn nothing_of_a_scene_is_left_after_production() {
    let water = tones(['R', 'T']);
    let mut app = held(SMALLEST);
    let rush = view(&app).phase;
    assert!(matches!(rush, Phase::LandRush(_)));
    show(&mut app, ColonyEvent::Flood, &[PlotId::at(2, 0)], TICKS);
    assert_eq!(covered(&app, (2, 0), water), 100);
    let mut play = app.world_mut().resource_mut::<Play>();
    play.stage(|view| view.phase = rush);
    app.update();
    assert_eq!(covered(&app, (2, 0), water), 0);
}

#[test]
fn a_land_sale_has_a_plain_map() {
    let (mut app, _) = at_sale(SMALLEST);
    let struck: Vec<_> = PlotId::all().collect();
    let event = ColonyEvent::Flood;
    let mut play = app.world_mut().resource_mut::<Play>();
    play.stage(|view| view.colony.happening = Some(Happening { event, struck }));
    app.update();
    let water = tones(['R', 'T']);
    assert!(PlotId::all().all(|plot| covered(&app, (plot.column(), plot.row()), water) == 0));
}

#[test]
fn a_scene_that_is_skipped_leaves_the_map_that_one_watched_does() {
    let after = |is_skipped| {
        let mut app = seeded_app(Duration::ZERO, SMALLEST, 1);
        leave_table(&mut app);
        run_until(&mut app, |phase| matches!(phase, Phase::Happening { .. }));
        if is_skipped {
            press_key(&mut app, character(' '));
        }
        run_until(&mut app, |phase| matches!(phase, Phase::Production(_)));
        app.update();
        let mut maps = app.world_mut().query_filtered::<&PixelBlock, With<Map>>();
        maps.single(app.world()).unwrap().rows.clone()
    };
    let map = after(true);
    assert!(map.concat().contains('R'), "the river is up");
    assert_eq!(map, after(false));
}

#[test]
fn every_scene_plays_in_a_window_of_any_size() {
    for plot in [17, 31, 33] {
        let mut app = held(window(plot));
        for event in ColonyEvent::ALL {
            for gone in [0, 30, 60, 90, TICKS] {
                show(&mut app, event, &[PlotId::at(2, 4)], gone);
            }
        }
    }
}
