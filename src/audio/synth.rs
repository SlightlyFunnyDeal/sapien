//! The waves of an early-80s sound chip, and the effects made of them.

use ron::error::SpannedError;
use serde::Deserialize;

use super::tune::{Voice, mixed};
use crate::game::{Cue, Effect};

/// Samples a second.
pub(in crate::audio) const SAMPLE_RATE: u32 = 44_100;

/// The shape of a voice's wave.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub(in crate::audio) enum Wave {
    Square,
    Triangle,
    Sawtooth,
    Noise,
}

impl Wave {
    /// Its height from -1 to 1 at `phase` of the way through its cycle, where
    /// `noise` is the noise for that cycle and a square is high for `width` of
    /// it.
    pub fn shaped(self, phase: f32, width: f32, noise: f32) -> f32 {
        match self {
            Self::Square if phase < width => 1.0,
            Self::Square => -1.0,
            Self::Triangle => 4.0 * (phase - 0.5).abs() - 1.0,
            Self::Sawtooth => 2.0 * phase - 1.0,
            Self::Noise => noise,
        }
    }
}

/// A shift register that stands in for chance, the same every time.
pub(in crate::audio) struct Noise(u16);

impl Default for Noise {
    fn default() -> Self {
        Self(0x7FFF)
    }
}

impl Noise {
    pub fn turn(&mut self) {
        let bit = (self.0 ^ (self.0 >> 1)) & 1;
        self.0 = (self.0 >> 1) | (bit << 14);
    }

    pub const fn level(&self) -> f32 {
        if self.0 & 1 == 0 { -1.0 } else { 1.0 }
    }
}

/// A beat of the effects, in seconds.
const MILLISECOND: f32 = 0.001;

/// Every effect, from `assets/sounds.ron`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::audio) struct Sounds {
    #[serde(rename = "move")]
    moved: Vec<Voice>,
    choose: Vec<Voice>,
    back: Vec<Voice>,
    launch: Vec<Voice>,
    page: Vec<Voice>,
    /// By race, in the rules' order.
    cats: [Throat; 9],
    refuse: Vec<Voice>,
    step: Vec<Voice>,
    boot: Vec<Voice>,
    go_in: Vec<Voice>,
    go_out: Vec<Voice>,
    buy: Vec<Voice>,
    equip: Vec<Voice>,
    upgrade: Vec<Voice>,
    survey: Vec<Voice>,
    place: Vec<Voice>,
    overwork: Vec<Voice>,
    inspect: Vec<Voice>,
    incite: Vec<Voice>,
    tip: Vec<Voice>,
    mischief: Vec<Voice>,
    murmur: Vec<Voice>,
    soup: Vec<Voice>,
    win: Vec<Voice>,
    alarm: Vec<Voice>,
    pounce: Vec<Voice>,
    miss: Vec<Voice>,
    escape: Vec<Voice>,
    stray: Vec<Voice>,
    /// By event, in the rules' order.
    scenes: [Vec<Voice>; crate::sim::ColonyEvent::ALL.len()],
    good_news: Vec<Voice>,
    bad_news: Vec<Voice>,
    beacon: Vec<Voice>,
    rush: Vec<Voice>,
    claim: Vec<Voice>,
    dot: Vec<Voice>,
    short: Vec<Voice>,
    bell: Vec<Voice>,
    offer: Vec<Voice>,
    sale: Vec<Voice>,
    sold_out: Vec<Voice>,
    tick: Vec<Voice>,
    close: Vec<Voice>,
    finish: Vec<Voice>,
    over: Vec<Voice>,
    reveal: Vec<Voice>,
    typed: Vec<Voice>,
    stamp: Vec<Voice>,
}

/// How a race sounds.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
struct Throat {
    /// How high it speaks, beside the notes of its call and of a refusal.
    pitch: f32,
    call: Vec<Voice>,
}

impl Sounds {
    pub fn from_ron(text: &str) -> Result<Self, SpannedError> {
        ron::from_str(text)
    }

    /// The effects the game ships with. Panics if `assets/sounds.ron` does
    /// not parse, which a test rules out.
    pub fn standard() -> Self {
        Self::from_ron(include_str!("../../assets/sounds.ron"))
            .expect("assets/sounds.ron parses, as its test checks")
    }

    /// The samples of a cue.
    pub fn render(&self, cue: Cue) -> Vec<f32> {
        let throat = match cue.effect {
            Effect::Call(race) | Effect::Refuse(race) => self.cats[race as usize].pitch,
            _ => 1.0,
        };
        let samples = mixed(self.of(cue.effect), MILLISECOND, cue.pitch * throat);
        samples.into_iter().map(|it| it * cue.volume).collect()
    }

    const fn of(&self, effect: Effect) -> &Vec<Voice> {
        match effect {
            Effect::Move => &self.moved,
            Effect::Choose => &self.choose,
            Effect::Back => &self.back,
            Effect::Launch => &self.launch,
            Effect::Page => &self.page,
            Effect::Call(race) => &self.cats[race as usize].call,
            Effect::Refuse(_) => &self.refuse,
            Effect::Step => &self.step,
            Effect::Boot => &self.boot,
            Effect::GoIn => &self.go_in,
            Effect::GoOut => &self.go_out,
            Effect::Buy => &self.buy,
            Effect::Equip => &self.equip,
            Effect::Upgrade => &self.upgrade,
            Effect::Survey => &self.survey,
            Effect::Place => &self.place,
            Effect::Overwork => &self.overwork,
            Effect::Inspect => &self.inspect,
            Effect::Incite => &self.incite,
            Effect::Tip => &self.tip,
            Effect::Mischief => &self.mischief,
            Effect::Murmur => &self.murmur,
            Effect::Soup => &self.soup,
            Effect::Win => &self.win,
            Effect::Alarm => &self.alarm,
            Effect::Pounce => &self.pounce,
            Effect::Miss => &self.miss,
            Effect::Escape => &self.escape,
            Effect::Stray => &self.stray,
            Effect::Scene(event) => &self.scenes[event as usize],
            Effect::GoodNews => &self.good_news,
            Effect::BadNews => &self.bad_news,
            Effect::Beacon => &self.beacon,
            Effect::Rush => &self.rush,
            Effect::Claim => &self.claim,
            Effect::Dot => &self.dot,
            Effect::Short => &self.short,
            Effect::Bell => &self.bell,
            Effect::Offer => &self.offer,
            Effect::Sale => &self.sale,
            Effect::SoldOut => &self.sold_out,
            Effect::Tick => &self.tick,
            Effect::Close => &self.close,
            Effect::Finish => &self.finish,
            Effect::Over => &self.over,
            Effect::Reveal => &self.reveal,
            Effect::Type => &self.typed,
            Effect::Stamp => &self.stamp,
        }
    }
}
