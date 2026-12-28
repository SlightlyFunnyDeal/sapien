//! What happens to the colony and to traders, on screen.

use super::*;
use crate::game::Effect;
use crate::game::news::{headline, what_happened};
use crate::sim::{Cause, Clock, ColonyEvent, Gain, Happening, Incident, SEATS};

/// An app in which something is happening to the colony.
fn while_it_happens(size: TerminalSize) -> App {
    let mut app = sized_app(Duration::ZERO, size);
    leave_table(&mut app);
    run_until(&mut app, |phase| matches!(phase, Phase::Happening { .. }));
    app.update();
    app
}

#[test]
fn the_colony_s_event_has_both_lines_to_itself() {
    for size in [SMALLEST, LARGE] {
        let mut app = while_it_happens(size);
        let happening = view(&app).colony.happening.unwrap();
        assert_eq!(happening.event, ColonyEvent::CropBlight);
        let told = what_happened(&happening, app.world().resource::<Play>());
        let start = told
            .split_whitespace()
            .take(4)
            .collect::<Vec<_>>()
            .join(" ");
        // Through its scene and for as long as nobody goes on from it.
        for _ in 0..150 {
            assert!(says(&mut app, &start), "{start}");
            assert!(says(&mut app, "CROP BLIGHT"));
            app.update();
        }
        assert!(view(&app).phase.is_pause());
        let scene = crate::game::scenes::scene(app.world().resource::<Play>());
        assert_eq!(scene.map(|it| it.done), Some(1.0), "what it left stays");
    }
}

#[test]
fn every_event_has_a_name_and_a_line_that_fits() {
    let app = app();
    let play = app.world().resource::<Play>();
    let mut said: Vec<_> = ColonyEvent::ALL
        .into_iter()
        .flat_map(|event| {
            let struck = |plots| Happening {
                event,
                struck: plots,
            };
            let kinds = [vec![], vec![PlotId(20)], vec![PlotId(20); 2]].map(struck);
            assert!(headline(event).len() <= 14);
            kinds.map(|it| what_happened(&it, play))
        })
        .collect();
    for line in &said {
        assert!(
            letters::wrapped(line, LARGE.cols.into()).len() <= 2,
            "{line}"
        );
    }
    said.sort();
    said.dedup();
    // The blight, lava and a rock say where they are, if anywhere, and the sand and the
    // jungle how much they took.
    assert_eq!(said.len(), ColonyEvent::ALL.len() + 1 + 2 + 2 + 2 + 1);
}

/// An app at the start of your turn whose cues are kept, after `gain` befell you for `cause`.
pub(super) fn befallen(cause: Cause, gain: Gain, size: TerminalSize) -> App {
    let mut rules = Rules::standard();
    let incident = vec![Incident { cause, gain }; SEATS];
    let incidents = &mut rules.incidents;
    incidents.chance = 1000;
    (incidents.good, incidents.bad) = (incident.clone(), incident);
    super::edges::turned(rules, size, |_| true)
}

#[test]
fn what_befell_you_is_on_a_card_until_your_clock_starts() {
    for size in [SMALLEST, LARGE] {
        let mut app = befallen(Cause::Vase, Gain::Credits(-40), size);
        let is_shown = |app: &mut App| on_the_box(app, "You pay 40.");
        assert!(is_shown(&mut app));
        assert!(on_the_box(&mut app, "A vase stood"));
        press_key(&mut app, character(' '));
        assert!(is_shown(&mut app), "a key too soon does nothing");
        run_until(
            &mut app,
            |phase| matches!(phase, Phase::Turn(turn) if matches!(turn.clock, Clock::Running(_))),
        );
        app.update();
        assert!(!is_shown(&mut app));
    }
}

/// How often each colour of the beacon's lamp is on `plot` in a second.
fn lamp(app: &mut App, plot: PlotId) -> [usize; 2] {
    let colours = Art::standard().beacon;
    let seen: Vec<_> = (0..20)
        .map(|_| {
            app.update();
            pixel_on(app, plot, (12, 10))
        })
        .collect();
    [colours.lit, colours.dark]
        .map(|colour| seen.iter().filter(|seen| **seen == colour.into()).count())
}

#[test]
fn what_befell_you_sounds_once_and_good_or_bad() {
    for (gain, effect) in [
        (Gain::Credits(-40), Effect::BadNews),
        (Gain::Credits(75), Effect::GoodNews),
    ] {
        let mut app = befallen(Cause::Vase, gain, SMALLEST);
        updates(&mut app, 20);
        assert_eq!(super::cue::count(&app, effect), 1);
    }
}

#[test]
fn the_beacon_is_told_and_blinks_on_its_plot() {
    for size in [SMALLEST, LARGE] {
        let mut rules = Rules::standard();
        (rules.beacon.one_in, rules.beacon.within_ticks) = (1, 1);
        let mut app = ruled_app(rules, Duration::ZERO, size, 7);
        leave_table(&mut app);
        let beacon = |app: &App| view(app).colony.beacon;
        for _ in 0..4000 {
            app.update();
            if beacon(&app).is_some() {
                break;
            }
        }
        let plot = beacon(&app).expect("one lights up every round");
        app.update();
        assert!(says(&mut app, "A salvage beacon is blinking."));
        run_until(
            &mut app,
            |phase| matches!(phase, Phase::Turn(turn) if turn.plot().is_some()),
        );
        app.update();
        let [lit, dark] = lamp(&mut app, plot);
        assert!(lit > 5 && dark > 5, "{lit} lit and {dark} dark");
        run_until(&mut app, |phase| !matches!(phase, Phase::Turn(_)));
        assert_eq!(lamp(&mut app, plot), [0, 0]);
    }
}
