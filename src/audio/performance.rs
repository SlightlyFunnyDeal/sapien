//! A tune while it plays: from its start, and then over and over until nobody
//! wants it any more.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Weak};
use std::time::Duration;

use rodio::{ChannelCount, Sample, SampleRate, Source};

use super::synth::SAMPLE_RATE;
use super::{MONO, RATE};

/// How many seconds a tune takes to fade away, and to come back.
pub(in crate::audio) const FADE: f32 = 0.35;

/// A tune as samples, and which of them it repeats from once it ends.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::audio) struct Samples {
    pub all: Arc<[f32]>,
    pub repeat_from: usize,
}

/// A source of a tune's samples. It counts its fades in samples and not in
/// frames, because a browser stops the frames of a page that is hidden.
#[derive(Debug)]
pub(in crate::audio) struct Performance {
    tune: Samples,
    at: usize,
    /// How loud it is just now, from 0 to 1.
    level: f32,
    is_on: Weak<AtomicBool>,
}

impl Performance {
    /// The tune from its start, and its switch. Turned off, the tune fades and
    /// stands still, and turned on again it goes on from where it was turned
    /// off. Once the switch is dropped it fades and ends.
    pub fn new(tune: Samples) -> (Self, Arc<AtomicBool>) {
        let switch = Arc::new(AtomicBool::new(true));
        let performance = Self {
            tune,
            at: 0,
            level: 1.0,
            is_on: Arc::downgrade(&switch),
        };
        (performance, switch)
    }
}

impl Iterator for Performance {
    type Item = Sample;

    fn next(&mut self) -> Option<Sample> {
        let is_on = self.is_on.upgrade().map(|it| it.load(Ordering::Relaxed));
        let (fade, before) = (FADE * SAMPLE_RATE as f32, self.level);
        let way = if is_on == Some(true) { 1.0 } else { -1.0 };
        self.level = (before + way / fade).clamp(0.0, 1.0);
        if self.level == 0.0 {
            if before > 0.0 {
                self.at = self.at.saturating_sub(fade as usize);
            }
            return is_on.map(|_| 0.0);
        }
        let sample = self.tune.all.get(self.at)?;
        self.at += 1;
        if self.at == self.tune.all.len() {
            self.at = self.tune.repeat_from;
        }
        Some(sample * self.level)
    }
}

impl Source for Performance {
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> ChannelCount {
        MONO
    }

    fn sample_rate(&self) -> SampleRate {
        RATE
    }

    fn total_duration(&self) -> Option<Duration> {
        None
    }
}
