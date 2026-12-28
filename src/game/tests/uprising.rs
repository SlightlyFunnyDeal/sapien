//! An uprising on screen: who runs, the hunt with its lines and sounds, and the
//! report.

use super::cue::{count, forget, listen};
use super::*;
use crate::game::Effect;
use crate::game::manual::{Page, Topic};
use crate::sim::{Loose, Suit, Uprising, UprisingStage};

/// Rules by which every human leaves as the second turns begin and stays where
/// they are, after a short first round.
pub(super) fn rebellious() -> Rules {
    let mut rules = Rules::standard();
    (rules.uprising.from, rules.uprising.share) = (-5000, 100);
    rules.uprising.run_speed = 0;
    (rules.market.declare_ticks, rules.market.auction_ticks) = (10, 20);
    rules
}

fn is_hunt_of(phase: &Phase, is_whose: impl Fn(SeatId) -> bool) -> bool {
    matches!(phase, Phase::Uprising(it) if it.hunter().is_some_and(is_whose))
}

pub(super) fn is_report(phase: &Phase) -> bool {
    matches!(phase, Phase::Uprising(it) if matches!(it.stage, UprisingStage::Report { .. }))
}

fn uprising(app: &App) -> Uprising {
    match view(app).phase {
        Phase::Uprising(uprising) => uprising,
        other => panic!("no uprising: {other:?}"),
    }
}

/// An app in which the humans have just risen.
pub(super) fn risen(rules: Rules, size: TerminalSize) -> App {
    let mut app = ruled_app(rules, Duration::ZERO, size, 7);
    reports_releases(&mut app, true);
    listen(&mut app);
    play_round(&mut app);
    leave_table(&mut app);
    run_until(&mut app, |phase| matches!(phase, Phase::Uprising(_)));
    app
}

/// An app as your hunt begins, which is the first.
fn hunting(rules: Rules, size: TerminalSize) -> App {
    let mut app = risen(rules, size);
    run_until(&mut app, |phase| is_hunt_of(phase, |seat| seat == SEAT));
    app.update();
    app
}

/// Whether `colour` is somewhere on who stands at `feet`.
fn wears(app: &App, feet: Position, colour: Color) -> bool {
    let side = i32::from(screen(app).plot);
    let on_screen = |pixels: i32| (pixels * side / 16) as u16;
    let (x, y) = (feet.x / SUBPIXELS, feet.y / SUBPIXELS);
    (x - 3..x + 3)
        .flat_map(|x| (y - 7..y).map(move |y| (x, y)))
        .any(|(x, y)| pixel(app, on_screen(x), on_screen(y)) == colour)
}

fn overalls(human: &Loose) -> Color {
    Art::standard().jobs[human.worker.job as usize]
        .colour
        .into()
}

fn of_the_hunt(ink: char) -> Color {
    let hunt = Art::standard().hunt;
    hunt.iter().find(|(it, _)| *it == ink).unwrap().1.into()
}

/// Walks your cat to where a human stands, one axis after the other.
fn chase(app: &mut App, to: Position) {
    let place = |app: &App| match uprising(app).stage {
        UprisingStage::Hunt(hunt) => hunt.at,
        other => panic!("no hunt: {other:?}"),
    };
    let ways = [
        (Key::ArrowLeft, Key::ArrowRight, true),
        (Key::ArrowUp, Key::ArrowDown, false),
    ];
    for (back, on, is_across) in ways {
        let short = |app: &App| {
            let at = place(app);
            if is_across { to.x - at.x } else { to.y - at.y }
        };
        let left = short(app);
        let key = if left < 0 { back } else { on };
        write_key(app, key.clone());
        while short(app).signum() == left.signum() && short(app).abs() > 3 * SUBPIXELS {
            app.update();
        }
        write_release(app, key);
        updates(app, 2);
    }
}

#[test]
fn everyone_who_left_is_seen_and_then_only_those_you_are_after() {
    for size in [SMALLEST, LARGE] {
        let mut rules = rebellious();
        // So that the bots take their humans to The Vet in the first round.
        rules.turn.upgrade_alloy = [0; 3];
        let mut app = risen(rules, size);
        app.update();
        assert_eq!(count(&app, Effect::Alarm), 1);
        press_key(&mut app, character('?'));
        let topic = Page::About(Topic::Restructuring);
        assert!(matches!(open(&app), Open::Manual { page, .. } if page == topic));
        press_key(&mut app, character('?'));
        assert!(says(&mut app, "Some of the humans have left their"));
        let loose = uprising(&app).loose;
        assert!(loose.len() > 1);
        let steel = Art::standard().human.steel.into();
        for human in &loose {
            assert!(wears(&app, human.at, overalls(human)), "{human:?}");
            let is_steel = human.worker.upgrades > 0;
            assert_eq!(wears(&app, human.at, steel), is_steel, "{human:?}");
        }
        assert!(loose.iter().any(|human| human.worker.upgrades > 0));
        run_until(&mut app, |phase| is_hunt_of(phase, |seat| seat == SEAT));
        app.update();
        let (yours, others): (Vec<_>, Vec<_>) =
            loose.into_iter().partition(|human| human.hunter == SEAT);
        assert!(!yours.is_empty() && !others.is_empty());
        for human in &yours {
            assert!(wears(&app, human.at, overalls(human)), "{human:?}");
        }
        for human in &others {
            assert!(!wears(&app, human.at, overalls(human)), "{human:?}");
        }
    }
}

#[test]
fn that_they_rose_is_told_before_how_they_whisper() {
    let mut rules = rebellious();
    rules.unrest.moods[0] = 1;
    let mut app = risen(rules, SMALLEST);
    app.update();
    assert!(says(&mut app, "Some of the humans have left their"));
    updates(&mut app, 60);
    assert!(says(
        &mut app,
        "The calm is wearing off, and the humans whisper."
    ));
}

#[test]
fn a_catch_leaves_dust_and_then_a_tin_and_a_miss_only_dust() {
    let (dust, label) = (of_the_hunt('d'), of_the_hunt('r'));
    for size in [SMALLEST, LARGE] {
        let mut app = hunting(rebellious(), size);
        let human = *uprising(&app).quarry(SEAT).next().unwrap();
        // Nobody is at the base's door.
        let door = match uprising(&app).stage {
            UprisingStage::Hunt(hunt) => hunt.at,
            other => panic!("no hunt: {other:?}"),
        };
        let suit = Art::standard().suit(Suit::Red).colour.into();
        assert!(!wears(&app, door, suit), "nobody asks where it went");
        press_key(&mut app, character(' '));
        updates(&mut app, 2);
        assert_eq!(count(&app, Effect::Miss), 1);
        assert!(wears(&app, door, dust));
        let side = i32::from(screen(&app).plot);
        let middle = |units: i32, up: i32| ((units / SUBPIXELS - up) * side / 16) as u16;
        let cat = pixel(&app, middle(door.x, 0), middle(door.y, 2));
        assert_eq!(cat, dust, "the dust hides the cat");
        updates(&mut app, 12);
        // The cat steps aside, as it would hide a tin.
        write_key(&mut app, Key::ArrowUp);
        updates(&mut app, 8);
        write_release(&mut app, Key::ArrowUp);
        assert!(!wears(&app, door, dust) && !wears(&app, door, label));

        chase(&mut app, human.at);
        forget(&mut app);
        press_key(&mut app, character(' '));
        updates(&mut app, 2);
        assert_eq!(count(&app, Effect::Pounce), 1);
        assert!(says(&mut app, "One human has been restructured."));
        write_key(&mut app, Key::ArrowUp);
        updates(&mut app, 1);
        assert_eq!(uprising(&app).hauls[0].caught, 1);
        assert!(wears(&app, human.at, dust));
        updates(&mut app, 10);
        assert!(wears(&app, human.at, label) && !wears(&app, human.at, dust));
        updates(&mut app, 24);
        assert!(!wears(&app, human.at, label));
    }
}

#[test]
fn whoever_runs_gets_away_and_the_last_of_them_is_told_too() {
    let mut rules = rebellious();
    rules.uprising.run_speed = 1024;
    let mut app = hunting(rules, SMALLEST);
    write_key(&mut app, Key::ArrowLeft);
    while is_hunt_of(&view(&app).phase, |seat| seat == SEAT) {
        app.update();
    }
    let after = count(&app, Effect::Escape);
    app.update();
    assert!(count(&app, Effect::Escape) >= after.max(1));
    assert!(says(&mut app, "'s human got away."));
}

#[test]
fn a_rivals_hunt_is_named_and_goes_as_fast_as_its_turns() {
    let mut rules = rebellious();
    rules.uprising.run_speed = Rules::standard().uprising.run_speed;
    let mut app = risen(rules, SMALLEST);
    run_until(&mut app, |phase| is_hunt_of(phase, |seat| seat != SEAT));
    // Any news of yours is over.
    updates(&mut app, 2);
    let rival = uprising(&app).hunter().unwrap();
    let phase = |app: &App| {
        let buffer = composed_buffer(app);
        let row = (0..144).map(|x| buffer.cell((x, 0)).unwrap());
        let mut cells =
            row.skip_while(|cell| cell.symbol() != "R" || cell.fg != suit(rival.0 as usize));
        cells.next().is_some()
    };
    assert!(phase(&app), "the top line is in the hunter's colour");
    let ticks = |app: &mut App| {
        let before = view(app).tick;
        app.update();
        view(app).tick - before
    };
    assert_eq!(ticks(&mut app), 1);
    press_key(&mut app, character('f'));
    assert_eq!(ticks(&mut app), 2);
    let is_told = (0..60).any(|_| {
        app.update();
        says(&mut app, "on all fours. Look away.")
    });
    assert!(is_told);
}

#[test]
fn the_last_round_s_report_has_no_price() {
    let mut rules = rebellious();
    rules.rounds = 2;
    let mut app = risen(rules, SMALLEST);
    run_until(&mut app, |phase| is_hunt_of(phase, |seat| seat == SEAT));
    run_until(&mut app, is_report);
    app.update();
    let frame = composed_frame(&app);
    assert!(frame.contains("No further action is planned") && !frame.contains("next round"));
}

#[test]
fn the_report_stays_until_space() {
    for size in [SMALLEST, LARGE] {
        let mut app = hunting(rebellious(), size);
        write_key(&mut app, Key::ArrowUp);
        write_release(&mut app, Key::ArrowUp);
        run_until(&mut app, is_report);
        updates(&mut app, 100);
        if size == SMALLEST {
            insta::assert_snapshot!(composed_frame(&app));
        } else {
            assert!(on_the_box(&mut app, "HUMANS COST 160 NEXT ROUND"));
        }
        press_key(&mut app, character(' '));
        app.update();
        assert!(!matches!(view(&app).phase, Phase::Uprising(_)));
        assert!(!composed_frame(&app).contains("Workforce restructured"));
        assert!(!on_the_box(&mut app, "HUMANS COST 160 NEXT ROUND"));
    }
}
