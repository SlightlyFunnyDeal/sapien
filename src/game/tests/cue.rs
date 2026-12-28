//! The cues a round gives, and turning them off.

use bevy_ecs::prelude::{MessageReader, ResMut, Resource};

use super::*;
use crate::game::cue::{Around, Awake, each_once};
use crate::game::{Cue, Effect};
use crate::sim::{ColonyEvent, Deed, Race, Refusal};

/// Every cue since the app started.
#[derive(Resource, Default)]
struct Heard(Vec<Cue>);

fn listening() -> App {
    let mut app = app();
    listen(&mut app);
    app
}

/// Keeps every cue from now on.
pub(super) fn listen(app: &mut App) {
    app.init_resource::<Heard>();
    app.add_systems(
        bevy_app::Last,
        |mut cues: MessageReader<Cue>, mut heard: ResMut<Heard>| {
            heard.0.extend(cues.read());
        },
    );
}

/// Forgets the cues so far.
pub(super) fn forget(app: &mut App) {
    app.world_mut().resource_mut::<Heard>().0.clear();
}

fn heard(app: &App) -> Vec<Cue> {
    app.world().resource::<Heard>().0.clone()
}

/// How loud each cue of an effect was, in hundredths.
pub(super) fn volumes(app: &App, effect: Effect) -> Vec<i32> {
    let cues = heard(app).into_iter().filter(|cue| cue.effect == effect);
    cues.map(|cue| (cue.volume * 100.0) as i32).collect()
}

pub(super) fn count(app: &App, effect: Effect) -> usize {
    let heard = &app.world().resource::<Heard>().0;
    heard.iter().filter(|cue| cue.effect == effect).count()
}

#[test]
fn a_round_sounds_its_claims_turns_trades_and_end() {
    let mut app = listening();
    play_round(&mut app);
    app.update();
    for effect in [
        Effect::Claim,
        Effect::Rush,
        Effect::Buy,
        Effect::Equip,
        Effect::Step,
        Effect::Boot,
        Effect::GoOut,
        Effect::Bell,
        Effect::Place,
        Effect::Win,
        Effect::Dot,
        Effect::Offer,
        Effect::Sale,
    ] {
        assert!(count(&app, effect) > 0, "{effect:?}");
    }
    let is_scene = |cue: &Cue| matches!(cue.effect, Effect::Scene(_));
    assert_eq!(heard(&app).into_iter().filter(is_scene).count(), 1);
    assert!(count(&app, Effect::Tick) >= 5);
    assert_eq!(count(&app, Effect::Close), 2, "the last has the round's");
    assert_eq!(count(&app, Effect::Finish), 1);
    let cues = heard(&app);
    let is_refusal = |cue: &Cue| matches!(cue.effect, Effect::Refuse(_));
    assert!(!cues.iter().any(is_refusal), "bots are told in private");
    let calls = cues
        .iter()
        .filter(|it| matches!(it.effect, Effect::Call(_)));
    assert_eq!(calls.count(), 4, "one for each turn");
    assert!(cues.iter().all(|cue| (0.5..=3.0).contains(&cue.pitch)));
    assert!(volumes(&app, Effect::Buy).iter().all(|it| *it == 50));
}

const AROUND: Around = Around {
    price: 30,
    race: Race::Void,
    is_rivals_turn: false,
};

#[test]
fn a_price_has_its_pitch_and_so_has_each_dot() {
    let cue = |event| Cue::of(event, AROUND).map(|cue| (cue.effect, (cue.pitch * 100.0) as i32));
    assert_eq!(cue(Event::SoldOut), Some((Effect::SoldOut, 100)));
    assert_eq!(cue(Event::Bid(60)), Some((Effect::Offer, 200)));
    assert_eq!(cue(Event::Ask(300)), Some((Effect::Offer, 300)));
    assert_eq!(cue(Event::Produced(1)), Some((Effect::Dot, 112)));
    let sale = |won| {
        cue(Event::Auctioned {
            plot: PlotId::at(0, 0),
            won,
        })
    };
    assert_eq!(sale(Some((SEAT, 160))), Some((Effect::Claim, 100)));
    assert_eq!(sale(None), None);
    assert_eq!(cue(Event::Produced(4)), Some((Effect::Dot, 150)));
    let refusal = Refusal::TooDear;
    let refused = |seat| Event::Refused { seat, refusal };
    assert_eq!(cue(refused(SEAT)), Some((Effect::Refuse(Race::Void), 100)));
    assert_eq!(cue(refused(SeatId(2))), None);
    let fed = |seat| Event::Fed { seat, units: 2 };
    assert_eq!(cue(fed(SEAT)), Some((Effect::Soup, 100)));
    assert_eq!(cue(fed(SeatId(2))), None);
}

#[test]
fn m_turns_off_the_music_and_then_all_sound() {
    let mut app = listening();
    let press = |app: &mut App| {
        forget(app);
        press_key(app, character('m'));
        app.update();
        sound(app)
    };
    assert_eq!(press(&mut app), Sound::NoMusic);
    assert_eq!(heard(&app), [Cue::new(Effect::Move)]);
    play_round(&mut app);
    assert!(count(&app, Effect::Buy) > 0, "the effects are left");
    assert_eq!(press(&mut app), Sound::Off);
    play_round(&mut app);
    app.update();
    assert_eq!(heard(&app), []);
    assert_eq!(press(&mut app), Sound::On);
    updates(&mut app, 2);
    let left = [Cue::new(Effect::Move)];
    assert_eq!(heard(&app), left, "nothing from while it was off");
}

#[test]
fn a_rival_is_quieter_and_only_your_own_business_warns_you() {
    let volume = |event| Cue::of(event, AROUND).map(|cue| (cue.volume * 100.0) as i32);
    let deed = Deed::Buy;
    assert_eq!(
        volume(Event::Did {
            seat: SEAT,
            deed,
            plot: None
        }),
        Some(100)
    );
    let rival = SeatId(1);
    assert_eq!(
        volume(Event::Did {
            seat: rival,
            deed,
            plot: None
        }),
        Some(50)
    );
    assert_eq!(volume(Event::Strayed(rival)), Some(50));
    assert_eq!(
        volume(Event::Bid(30)),
        Some(100),
        "an auction is everyone's"
    );
    let (good, units) = (Good::Power, 1);
    let short = |seat| volume(Event::Short { seat, good, units });
    assert_eq!((short(SEAT), short(rival)), (Some(100), None));
    let (from, to) = (Mood::Calm, Mood::Uneasy);
    let turned = |from, to| volume(Event::MoodChanged { from, to });
    assert_eq!((turned(from, to), turned(to, from)), (Some(100), None));
    let (good, plot) = (Good::Alloy, PlotId::at(0, 0));
    let stolen = |seat| volume(Event::Stolen { seat, good, units });
    let sabotaged = |seat| volume(Event::Sabotaged { seat, plot });
    assert_eq!((stolen(SEAT), stolen(rival)), (Some(100), None));
    assert_eq!((sabotaged(SEAT), sabotaged(rival)), (Some(100), None));
    let theirs = Around {
        is_rivals_turn: true,
        ..AROUND
    };
    assert_eq!(volume(Event::Countdown(5)), Some(100));
    assert_eq!(Cue::of(Event::Countdown(5), theirs), None);
}

#[test]
fn each_event_has_its_sound_and_the_salvage_like_a_win() {
    let effect = |event| Cue::of(event, AROUND).map(|cue| cue.effect);
    let happened = |event| effect(Event::Happened(event));
    for event in ColonyEvent::ALL {
        assert_eq!(happened(event), Some(Effect::Scene(event)));
    }
    assert_eq!(effect(Event::BeaconLit), Some(Effect::Beacon));
    let (seat, credits) = (SeatId(1), 100);
    let salvaged = Cue::of(Event::Salvaged { seat, credits }, AROUND);
    assert_eq!(salvaged, Some(Cue::by(seat, Effect::Win)));
}

#[test]
fn each_deed_sounds_like_itself() {
    for (deed, effect) in [
        (Deed::Buy, Effect::Buy),
        (Deed::Equip(Good::Alloy), Effect::Equip),
        (Deed::Upgrade, Effect::Upgrade),
        (Deed::Survey, Effect::Survey),
        (Deed::Place, Effect::Place),
        (Deed::PickUp, Effect::Place),
        (Deed::Read, Effect::Place),
        (Deed::Incite, Effect::Incite),
        (Deed::Ask, Effect::Tip),
    ] {
        let cue = Cue::of(
            Event::Did {
                seat: SEAT,
                deed,
                plot: None,
            },
            AROUND,
        );
        assert_eq!(cue, Some(Cue::new(effect)));
    }
}

#[test]
fn a_page_is_silent_until_a_key_other_than_esc() {
    let mut app = listening();
    app.insert_resource(Awake(false));
    press_key(&mut app, Key::Escape);
    app.update();
    assert_eq!(heard(&app), []);
    press_key(&mut app, Key::ArrowDown);
    app.update();
    assert_eq!(heard(&app), [Cue::new(Effect::Move)]);
}

#[test]
fn a_window_too_small_to_show_it_is_silent() {
    let mut app = listening();
    app.insert_resource(TerminalSize::new(100, 30));
    app.update();
    press_key(&mut app, Key::Escape);
    app.update();
    assert_eq!(heard(&app), []);
}

#[test]
fn a_frame_gives_each_effect_once_at_its_loudest() {
    let (yours, theirs) = (
        Cue::by(SEAT, Effect::Claim),
        Cue::by(SeatId(1), Effect::Claim),
    );
    let tick = Cue::new(Effect::Tick);
    assert_eq!(each_once([theirs, tick, yours, theirs]), [yours, tick]);
}

#[test]
fn a_fast_bots_steps_are_silent_and_the_rest_of_its_turn_is_not() {
    let steps_at = |speed| {
        let mut app = listening();
        until_a_rivals_turn(&mut app);
        app.world_mut().resource_mut::<Play>().speed = speed;
        forget(&mut app);
        run_until(&mut app, |phase| matches!(phase, Phase::Production(_)));
        assert!(count(&app, Effect::Buy) > 0);
        volumes(&app, Effect::Step)
    };
    let steps = steps_at(1);
    assert!(steps.len() > 20 && steps.iter().all(|it| *it <= 50));
    assert_eq!(steps_at(2), []);
}

#[test]
fn your_own_turn_is_heard_in_full() {
    let mut app = listening();
    until_your_turn(&mut app);
    app.update();
    let call = Effect::Call(Race::Orange);
    assert!(volumes(&app, call).contains(&100));
    press_key(&mut app, character(' '));
    app.update();
    assert_eq!(volumes(&app, Effect::Refuse(Race::Orange)), [100]);
    forget(&mut app);
    walk_out(&mut app, Key::ArrowRight);
    assert_eq!(volumes(&app, Effect::GoOut), [100]);
    assert!(volumes(&app, Effect::Step).contains(&100));
    updates(&mut app, 2);
    let steps = count(&app, Effect::Step);
    updates(&mut app, 20);
    assert_eq!(count(&app, Effect::Step), steps, "it stands still");
}

#[test]
fn the_pause_box_and_the_manual_sound_while_the_game_is_held() {
    let mut app = listening();
    for (key, effect) in [
        (Key::Escape, Effect::Choose),
        (Key::ArrowDown, Effect::Move),
        (character(' '), Effect::Choose),
        (Key::ArrowRight, Effect::Page),
        (Key::Escape, Effect::Back),
        (Key::Escape, Effect::Back),
    ] {
        forget(&mut app);
        press_key(&mut app, key);
        app.update();
        assert_eq!(heard(&app), [Cue::new(effect)]);
    }
}

#[test]
fn the_title_and_the_choices_sound() {
    let mut app = title_app(Rules::standard(), Duration::ZERO, SMALLEST, 7);
    listen(&mut app);
    launch(&mut app);
    app.update();
    let effects: Vec<_> = heard(&app).iter().map(|cue| cue.effect).collect();
    let call = Effect::Call(Race::Orange);
    assert_eq!(
        effects,
        [Effect::Launch, Effect::Choose, call, Effect::Launch]
    );
}

#[test]
fn the_last_round_ends_with_the_games_own_sound() {
    let mut rules = Rules::standard();
    rules.rounds = 1;
    let mut app = ruled_app(rules, Duration::ZERO, SMALLEST, 7);
    listen(&mut app);
    leave_table(&mut app);
    run_until(&mut app, |phase| *phase == Phase::Over);
    app.update();
    assert_eq!(count(&app, Effect::Over), 1);
    assert_eq!(count(&app, Effect::Finish), 0);
}
