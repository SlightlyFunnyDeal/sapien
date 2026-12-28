//! The synthesizer's tests. None opens a device.

use super::performance::{Performance, Samples};
use super::synth::{SAMPLE_RATE, Sounds};
use super::tune::{Score, Tunes, Voice, mixed, muffled, notes};
use super::{Device, Speaker};
use crate::game::{Cue, Effect, Tune};
use crate::sim::{ColonyEvent, Mood, Race, Rules, TICKS_PER_SECOND};
use std::sync::atomic::Ordering;

const EFFECTS: [Effect; 45] = [
    Effect::Move,
    Effect::Choose,
    Effect::Back,
    Effect::Launch,
    Effect::Page,
    Effect::Step,
    Effect::Boot,
    Effect::GoIn,
    Effect::GoOut,
    Effect::Buy,
    Effect::Equip,
    Effect::Upgrade,
    Effect::Survey,
    Effect::Place,
    Effect::Overwork,
    Effect::Inspect,
    Effect::Incite,
    Effect::Tip,
    Effect::Mischief,
    Effect::Murmur,
    Effect::Soup,
    Effect::Win,
    Effect::Alarm,
    Effect::Pounce,
    Effect::Miss,
    Effect::Escape,
    Effect::Stray,
    Effect::GoodNews,
    Effect::BadNews,
    Effect::Beacon,
    Effect::Rush,
    Effect::Claim,
    Effect::Dot,
    Effect::Short,
    Effect::Bell,
    Effect::Offer,
    Effect::Sale,
    Effect::SoldOut,
    Effect::Tick,
    Effect::Close,
    Effect::Finish,
    Effect::Over,
    Effect::Reveal,
    Effect::Type,
    Effect::Stamp,
];

const fn cue(effect: Effect, pitch: f32) -> Cue {
    Cue {
        effect,
        pitch,
        volume: 1.0,
    }
}

/// One voice as the data files write it, played with a beat of a millisecond.
fn play(voice: &str, pitch: f32) -> Vec<f32> {
    let voice: Voice = ron::from_str(voice).unwrap();
    mixed(&[voice], 0.001, pitch)
}

/// How many times the samples rise through zero.
fn cycles(samples: &[f32]) -> usize {
    let rises = |pair: &&[f32]| pair[0] < 0.0 && pair[1] >= 0.0;
    samples.windows(2).filter(rises).count()
}

#[test]
fn every_effect_is_heard_and_none_is_loud_enough_to_clip() {
    let sounds = Sounds::standard();
    let cats = Race::ALL.map(|race| [Effect::Call(race), Effect::Refuse(race)]);
    let cats = cats.into_iter().flatten();
    let scenes = ColonyEvent::ALL.map(Effect::Scene);
    for effect in EFFECTS.into_iter().chain(cats).chain(scenes) {
        for pitch in [0.5, 1.0, 3.0] {
            let samples = sounds.render(cue(effect, pitch));
            let peak = samples
                .iter()
                .fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
            assert!((0.03..=0.35).contains(&peak), "{effect:?}: {peak}");
            let length = samples.len() as f32 / SAMPLE_RATE as f32;
            assert!((0.02..=2.0).contains(&length), "{effect:?}: {length} s");
        }
    }
}

#[test]
fn every_race_has_a_call_of_its_own_and_a_cue_its_volume() {
    let sounds = Sounds::standard();
    let calls = Race::ALL.map(|race| sounds.render(cue(Effect::Call(race), 1.0)));
    for (at, call) in calls.iter().enumerate() {
        assert!(!calls[..at].contains(call), "{:?}", Race::ALL[at]);
    }
    let grumble = |race| cycles(&sounds.render(cue(Effect::Refuse(race), 1.0)));
    assert!(grumble(Race::MaineCoon) < grumble(Race::Sphynx));
    let quiet = Cue {
        volume: 0.5,
        ..cue(Effect::Buy, 1.0)
    };
    let halved = sounds.render(cue(Effect::Buy, 1.0)).into_iter();
    let halved: Vec<_> = halved.map(|sample| sample * 0.5).collect();
    assert_eq!(sounds.render(quiet), halved);
}

#[test]
fn every_scene_has_a_sound_of_its_own() {
    let sounds = Sounds::standard();
    let scenes = ColonyEvent::ALL.map(|event| sounds.render(cue(Effect::Scene(event), 1.0)));
    for (at, scene) in scenes.iter().enumerate() {
        assert!(!scenes[..at].contains(scene), "{:?}", ColonyEvent::ALL[at]);
    }
}

#[test]
fn a_note_has_its_pitch_and_length_on_every_tuned_wave() {
    for wave in ["Square", "Triangle", "Sawtooth"] {
        let voice = format!(r#"(wave: {wave}, volume: 1, notes: "440:500")"#);
        assert_eq!(play(&voice, 1.0).len(), SAMPLE_RATE as usize / 2);
        for (pitch, expected) in [(1.0, 220), (2.0, 440)] {
            let heard = cycles(&play(&voice, pitch));
            assert!(heard.abs_diff(expected) <= 1, "{wave}: {heard}");
        }
    }
}

#[test]
fn a_glide_goes_from_its_first_pitch_to_its_last() {
    let samples = play(r#"(wave: Triangle, volume: 1, notes: "220>880:1000")"#, 1.0);
    let tenth = samples.len() / 10;
    let start = cycles(&samples[..tenth]);
    let end = cycles(&samples[9 * tenth..]);
    assert!((22..=26).contains(&start), "{start}");
    assert!((80..=88).contains(&end), "{end}");
}

#[test]
fn a_note_fades_and_a_rest_is_silent() {
    let voice = r#"(wave: Square, volume: 0.5, decay: 0.1, sustain: 0, notes: "440:100 -:100")"#;
    let samples = play(voice, 1.0);
    let (note, rest) = samples.split_at(samples.len() / 2);
    assert!(note[0].abs() < 0.01, "no click");
    assert!(note[200].abs() > 0.4);
    assert!(note[note.len() - 1].abs() < 0.01);
    assert!(rest.iter().all(|sample| *sample == 0.0));
}

#[test]
fn noise_has_no_pitch_and_is_the_same_every_time() {
    let voice = r#"(wave: Noise, volume: 1, notes: "5000:200")"#;
    let samples = play(voice, 1.0);
    assert_eq!(samples, play(voice, 1.0));
    let ups = samples.iter().filter(|sample| **sample > 0.0).count();
    let share = ups * 100 / samples.len();
    assert!((40..=60).contains(&share), "{share}% of it is up");
}

#[test]
fn a_sound_file_with_a_missing_effect_is_an_error() {
    let shipped = include_str!("../../assets/sounds.ron");
    assert!(Sounds::from_ron(&shipped.replace("tick:", "tock:")).is_err());
}

#[test]
fn notes_are_read_by_name_by_hertz_and_as_rests() {
    let read = notes("A4:2 -:1 Bb1~:3 C#5:1 31.8>A4:0.5");
    let round = |(from, to): (f32, f32)| (from.round(), to.round());
    let hertz: Vec<_> = read.iter().map(|note| note.hertz.map(round)).collect();
    assert_eq!(
        hertz,
        [
            Some((440.0, 440.0)),
            None,
            Some((58.0, 58.0)),
            Some((554.0, 554.0)),
            Some((32.0, 440.0)),
        ]
    );
    let beats: Vec<_> = read.iter().map(|note| note.beats).collect();
    assert_eq!(beats, [2.0, 1.0, 3.0, 1.0, 0.5]);
    let slides: Vec<_> = read.iter().map(|note| note.slides).collect();
    assert_eq!(slides, [false, false, true, false, false]);
}

#[test]
fn every_tune_is_heard_and_repeats_from_its_mark() {
    let tunes = Tunes::standard();
    let seconds = |samples: &[f32]| samples.len() as f32 / SAMPLE_RATE as f32;
    for (tune, start, repeated) in [
        (Tune::Theme, 16.0 * 0.24, 80.0 * 0.24),
        (Tune::March, 0.0, 32.0 * 0.2),
        (Tune::Engine, 0.0, 2.2),
        (Tune::Machine, 0.0, 2.2),
        (Tune::Rush, 0.0, 64.0 * 0.157),
        (Tune::Turns(Mood::Calm), 0.0, 256.0 * 0.2),
        (Tune::Turns(Mood::Uneasy), 0.0, 256.0 * 0.2),
        (Tune::Turns(Mood::Angry), 0.0, 64.0 * 0.2),
        (Tune::Auction, 0.0, 64.0 * 0.25),
        (Tune::Hunt, 0.0, 192.0 * 0.1),
    ] {
        let score = tunes.of(tune);
        let beats = |voice: &Voice| notes(&voice.notes).iter().map(|it| it.beats).sum::<f32>();
        let longest = score.voices.iter().map(beats).fold(0.0, f32::max);
        let fits = |voice: &Voice| longest % beats(voice) == 0.0;
        assert!(score.voices.iter().all(fits), "{tune:?}");
        let Samples { all, repeat_from } = score.samples();
        let (first, again) = all.split_at(*repeat_from);
        assert!((seconds(first) - start).abs() < 0.01, "{tune:?}");
        assert!((seconds(again) - repeated).abs() < 0.01, "{tune:?}");
        let peak = again
            .iter()
            .fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
        let most = if tune == Tune::Engine { 0.31 } else { 0.23 };
        assert!((0.1..most).contains(&peak), "{tune:?}: {peak}");
    }
}

#[test]
fn a_land_rush_is_over_just_before_its_tune_is() {
    let tune = Tunes::standard().of(Tune::Rush).samples().clone();
    let clock = f32::from(Rules::standard().rush.ticks) / TICKS_PER_SECOND as f32;
    let left = tune.all.len() as f32 / SAMPLE_RATE as f32 - clock;
    assert!((0.0..0.3).contains(&left), "{left}");
    let end = &tune.all[tune.all.len() - SAMPLE_RATE as usize / 4..];
    let is_silent = |sample: &f32| sample.abs() < 0.03;
    assert!(end.iter().all(is_silent), "nothing is cut off");
}

#[test]
fn an_engine_and_a_machine_hum_low_and_join_up_where_they_repeat() {
    let tunes = Tunes::standard();
    for (tune, low) in [(Tune::Engine, 60..=80), (Tune::Machine, 100..=120)] {
        let hum = &tunes.of(tune).samples().all;
        let heard = cycles(hum);
        assert!(low.contains(&heard), "{tune:?}: {heard} cycles in 2.2 s");
        // Twice over, as a cycle that is cut short where it repeats would click.
        let twice = [&hum[..], hum].concat();
        let rises = (1..twice.len()).filter(|at| twice[at - 1] < 0.0 && twice[*at] >= 0.0);
        let rises: Vec<_> = rises.collect();
        let long = rises.windows(2).map(|pair| pair[1] - pair[0]);
        let (short, long) = (long.clone().min().unwrap(), long.max().unwrap());
        assert!(long - short < long / 10, "{tune:?}: {short} to {long}");
    }
}

#[test]
fn the_muffle_takes_the_top_off_and_keeps_the_bottom() {
    let buzz: Vec<f32> = (0..4410)
        .map(|at| if at % 2 == 0 { 1.0 } else { -1.0 })
        .collect();
    let quiet = muffled(&buzz, 260.0);
    assert!(quiet.iter().all(|sample| sample.abs() < 0.05));
    let steady = muffled(&vec![1.0; 4410], 260.0)[2000];
    assert!((steady - 1.0).abs() < 0.01, "{steady}");
}

#[test]
fn a_short_voice_is_repeated_until_the_longest_ends() {
    let score = |tick: &str| {
        let voices = format!(
            r#"[(wave: Triangle, volume: 1, notes: "440:8"), (wave: Square, volume: 1, notes: "{tick}")]"#
        );
        let score = format!("(beat: 100, repeat_from: 0, loudest: 0.2, voices: {voices})");
        ron::from_str::<Score>(&score).unwrap().samples().clone()
    };
    assert_eq!(score("880:1 -:3"), score("880:1 -:3 880:1 -:3"));
    assert_ne!(score("880:1 -:3"), score("880:1 -:7"));
}

/// How many samples a tune takes to fade.
const FADE: usize = (super::performance::FADE * SAMPLE_RATE as f32) as usize + 2;

/// A tune as steady as can be: its start at a half, and what repeats at one.
fn steady() -> Samples {
    let all = [[0.5; 100], [1.0; 100]].concat().into();
    Samples {
        all,
        repeat_from: 100,
    }
}

#[test]
fn a_tune_plays_its_start_once_and_the_rest_for_ever() {
    let (tune, _switch) = Performance::new(Samples {
        all: [1.0, 2.0, 3.0, 4.0].into(),
        repeat_from: 2,
    });
    let heard: Vec<_> = tune.take(9).collect();
    assert_eq!(heard, [1.0, 2.0, 3.0, 4.0, 3.0, 4.0, 3.0, 4.0, 3.0]);
}

#[test]
fn a_held_tune_fades_stands_still_and_goes_on_from_there() {
    let all: Vec<f32> = (1..=100_000).map(|at| at as f32).collect();
    let (mut tune, switch) = Performance::new(Samples {
        all: all.into(),
        repeat_from: 0,
    });
    assert_eq!(tune.nth(9), Some(10.0));
    switch.store(false, Ordering::Relaxed);
    let fading: Vec<_> = tune.by_ref().take(FADE).collect();
    let sounding = fading.iter().take_while(|sample| **sample > 0.0).count();
    assert!(sounding > FADE - 5 && sounding < FADE, "{sounding}");
    assert_eq!(tune.nth(SAMPLE_RATE as usize), Some(0.0), "it is not over");
    switch.store(true, Ordering::Relaxed);
    let back = tune.nth(FADE).unwrap() - (10 + FADE) as f32;
    assert!((0.0..=2.0).contains(&back), "off by {back}");
}

#[test]
fn a_fade_goes_down_and_up_without_a_click() {
    let (mut tune, switch) = Performance::new(steady());
    tune.nth(500);
    switch.store(false, Ordering::Relaxed);
    let mut heard: Vec<_> = tune.by_ref().take(FADE / 2).collect();
    switch.store(true, Ordering::Relaxed);
    heard.extend(tune.take(FADE));
    let step = |pair: &[f32]| (pair[1] - pair[0]).abs();
    assert!(heard.windows(2).map(step).fold(0.0, f32::max) < 0.001);
    let least = heard.iter().copied().fold(1.0, f32::min);
    assert!((0.4..0.6).contains(&least), "{least}");
    assert_eq!(heard.last(), Some(&1.0));
}

#[test]
fn a_tune_nobody_wants_fades_and_ends() {
    let (tune, switch) = Performance::new(steady());
    drop(switch);
    let heard = tune.take(2 * FADE).count();
    assert!(heard > FADE - 5 && heard < FADE, "{heard}");
}

#[test]
fn the_same_tune_goes_on_and_another_takes_its_place() {
    let mut speaker = Speaker {
        sounds: Sounds::standard(),
        tunes: Tunes::standard(),
        playing: None,
        device: Device::Missing,
    };
    assert!(speaker.change(None).is_none());
    let mut theme = speaker.change(Some(Tune::Theme)).expect("it starts");
    theme.nth(1000);
    assert!(speaker.change(None).is_none(), "held");
    assert_eq!(theme.nth(FADE), Some(0.0));
    assert!(speaker.change(Some(Tune::Theme)).is_none(), "it goes on");
    assert!(theme.by_ref().take(FADE).any(|sample| sample != 0.0));
    let march = speaker.change(Some(Tune::March)).expect("it starts");
    let rest = theme.take(2 * FADE).count();
    assert!(rest < FADE, "the theme fades and ends");
    assert_eq!(march.take(10 * FADE).count(), 10 * FADE);
}
