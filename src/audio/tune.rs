//! Voices, which play the music and the effects: each a wave with a shape, an
//! envelope and a muffle, written as notes in text. A tune is up to three.

use std::cell::OnceCell;
use std::f32::consts::TAU;

use ron::error::SpannedError;
use serde::Deserialize;

use super::performance::Samples;
use super::synth::{Noise, SAMPLE_RATE, Wave};
use crate::game::Tune;
use crate::sim::Mood;

/// How many seconds a pulse width takes to swing out and back.
const SWEEP: f32 = 2.2;
/// How many seconds a note takes to reach its full volume, and to fall silent
/// at its end. Starting or stopping at once would click.
const ATTACK: f32 = 0.004;
const RELEASE: f32 = 0.012;
/// How long a slide takes to reach its note, and from how far above.
const SLIDE: f32 = 0.18;
const FOURTH: f32 = 4.0 / 3.0;

/// One part of a tune or an effect.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::audio) struct Voice {
    wave: Wave,
    volume: f32,
    /// How much of a square's cycle is high, and how far that swings.
    #[serde(default = "half")]
    width: f32,
    #[serde(default)]
    sweep: f32,
    /// Seconds for a note to fall to the level it holds.
    #[serde(default = "half")]
    decay: f32,
    #[serde(default = "whole")]
    sustain: f32,
    /// Above this many hertz the voice is muffled.
    #[serde(default)]
    cutoff: Option<f32>,
    /// Whether its notes run on with no start or end.
    #[serde(default)]
    is_drone: bool,
    pub notes: String,
}

const fn half() -> f32 {
    0.5
}

const fn whole() -> f32 {
    1.0
}

/// A tune: its voices played together, from its start, and then over and over
/// from one of its beats. A voice shorter than the longest is repeated until
/// that one ends.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::audio) struct Score {
    /// Milliseconds a beat.
    beat: u32,
    repeat_from: u32,
    /// How loud it is at its loudest, from 0 to 1.
    loudest: f32,
    pub voices: Vec<Voice>,
    /// What it sounds like, once somebody has asked.
    #[serde(skip)]
    samples: OnceCell<Samples>,
}

/// A note: the hertz it starts and ends on, or `None` for a rest, how many
/// beats it lasts, and whether it slides down to its pitch.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::audio) struct Note {
    pub hertz: Option<(f32, f32)>,
    pub beats: f32,
    pub slides: bool,
}

/// The notes of a text such as `"A4:2 -:1 Bb2~:3 31.8:1 A4>E5:2"`. Panics on a note
/// it cannot read, which a test rules out for the tunes the game ships with.
pub(in crate::audio) fn notes(text: &str) -> Vec<Note> {
    text.split_whitespace()
        .map(|token| {
            let (name, beats) = token.split_once(':').expect("a note has a length");
            let beats = beats.parse().expect("a length is a number");
            let slides = name.ends_with('~');
            let name = name.trim_end_matches('~');
            let hertz = (name != "-").then(|| {
                let (from, to) = name.split_once('>').unwrap_or((name, name));
                (pitch(from), pitch(to))
            });
            Note {
                hertz,
                beats,
                slides,
            }
        })
        .collect()
}

/// The hertz of a note named like `A4` or `Bb1`, or given as a number.
fn pitch(name: &str) -> f32 {
    if name.starts_with(|first: char| first.is_ascii_digit()) {
        return name.parse().expect("a pitch is a number");
    }
    let mut letters = name.chars();
    let step = match letters.next() {
        Some('C') => 0,
        Some('D') => 2,
        Some('E') => 4,
        Some('F') => 5,
        Some('G') => 7,
        Some('A') => 9,
        Some('B') => 11,
        _ => panic!("no note is called {name}"),
    };
    let rest = letters.as_str();
    let sharps = rest.chars().take_while(|sign| matches!(sign, '#' | 'b'));
    let shift: i32 = sharps.map(|sign| if sign == '#' { 1 } else { -1 }).sum();
    let octave: i32 = rest
        .trim_start_matches(['#', 'b'])
        .parse()
        .expect("an octave");
    let from_a4 = step + shift + 12 * (octave + 1) - 69;
    440.0 * 2_f32.powf(from_a4 as f32 / 12.0)
}

impl Score {
    /// Its samples, which take a while to make the first time.
    pub fn samples(&self) -> &Samples {
        self.samples.get_or_init(|| self.render())
    }

    fn render(&self) -> Samples {
        let beat = self.beat as f32 / 1000.0;
        let voices: Vec<_> = self.voices.iter().map(|it| it.render(beat, 1.0)).collect();
        let length = voices.iter().map(Vec::len).max().unwrap_or(0);
        let mut mixed = vec![0.0; length];
        for voice in voices {
            for (all, one) in mixed.iter_mut().zip(voice.iter().cycle()) {
                *all += one;
            }
        }
        let peak = mixed
            .iter()
            .fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
        let scale = if peak > 0.0 { self.loudest / peak } else { 0.0 };
        for sample in &mut mixed {
            *sample *= scale;
        }
        Samples {
            all: mixed.into(),
            repeat_from: (self.repeat_from as f32 * beat * SAMPLE_RATE as f32) as usize,
        }
    }
}

/// The samples of `voices` played together, a beat lasting `beat` seconds and
/// every pitch multiplied by `pitch`.
pub(in crate::audio) fn mixed(voices: &[Voice], beat: f32, pitch: f32) -> Vec<f32> {
    let voices: Vec<_> = voices.iter().map(|it| it.render(beat, pitch)).collect();
    let length = voices.iter().map(Vec::len).max().unwrap_or(0);
    let mut mixed = vec![0.0; length];
    for voice in &voices {
        for (all, one) in mixed.iter_mut().zip(voice) {
            *all += one;
        }
    }
    mixed
}

impl Voice {
    /// Its samples. What it is muffled above moves with its pitch.
    fn render(&self, beat: f32, pitch: f32) -> Vec<f32> {
        let rate = SAMPLE_RATE as f32;
        let (mut samples, mut phase, mut noise) = (Vec::new(), 0.0_f32, Noise::default());
        for note in notes(&self.notes) {
            let length = (note.beats * beat * rate) as usize;
            let Some((from, to)) = note.hertz else {
                samples.resize(samples.len() + length, 0.0);
                continue;
            };
            let (mut hertz, glide) = (from, (to / from).powf(1.0 / length.max(1) as f32));
            for sample in 0..length {
                let (time, all) = (sample as f32 / rate, samples.len() as f32 / rate);
                let slide = if note.slides {
                    FOURTH.powf((1.0 - time / SLIDE).max(0.0))
                } else {
                    1.0
                };
                phase += hertz * slide * pitch / rate;
                hertz *= glide;
                if phase >= 1.0 {
                    phase = phase.fract();
                    noise.turn();
                }
                let width = if self.sweep == 0.0 {
                    self.width
                } else {
                    self.width + self.sweep * (TAU * all / SWEEP).sin()
                };
                let level = self.envelope(time, (length - sample) as f32 / rate);
                samples.push(self.wave.shaped(phase, width, noise.level()) * level);
            }
        }
        match self.cutoff {
            Some(cutoff) => muffled(&samples, cutoff * pitch),
            None => samples,
        }
    }

    /// How loud a note is `time` into it with `left` seconds to go.
    fn envelope(&self, time: f32, left: f32) -> f32 {
        if self.is_drone {
            return self.volume;
        }
        let fall = (-time / self.decay.max(0.001) * 4.0).exp();
        let held = self.sustain + (1.0 - self.sustain) * fall;
        self.volume * held * (time / ATTACK).min(1.0) * (left / RELEASE).min(1.0)
    }
}

/// `samples` with what is above `cutoff` hertz taken off by two gentle
/// filters, one after the other. It is run over them twice and the second time
/// kept, so the sound joins up where it repeats.
pub(in crate::audio) fn muffled(samples: &[f32], cutoff: f32) -> Vec<f32> {
    let share = 1.0 - (-TAU * cutoff / SAMPLE_RATE as f32).exp();
    let (mut first, mut second) = (0.0, 0.0);
    let mut out = Vec::with_capacity(samples.len());
    for pass in 0..2 {
        for sample in samples {
            first += share * (sample - first);
            second += share * (first - second);
            if pass == 1 {
                out.push(second);
            }
        }
    }
    out
}

/// Every tune, from `assets/tunes.ron`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::audio) struct Tunes {
    theme: Score,
    march: Score,
    rush: Score,
    calm: Score,
    uneasy: Score,
    angry: Score,
    auction: Score,
    hunt: Score,
    engine: Score,
    machine: Score,
}

impl Tunes {
    pub fn from_ron(text: &str) -> Result<Self, SpannedError> {
        ron::from_str(text)
    }

    /// The tunes the game ships with. Panics if `assets/tunes.ron` does not
    /// parse, which a test rules out.
    pub fn standard() -> Self {
        Self::from_ron(include_str!("../../assets/tunes.ron"))
            .expect("assets/tunes.ron parses, as its test checks")
    }

    pub const fn of(&self, tune: Tune) -> &Score {
        match tune {
            Tune::Theme => &self.theme,
            Tune::March => &self.march,
            Tune::Rush => &self.rush,
            Tune::Turns(Mood::Calm) => &self.calm,
            Tune::Turns(Mood::Uneasy) => &self.uneasy,
            Tune::Turns(Mood::Angry | Mood::Furious) => &self.angry,
            Tune::Auction => &self.auction,
            Tune::Hunt => &self.hunt,
            Tune::Engine => &self.engine,
            Tune::Machine => &self.machine,
        }
    }
}
