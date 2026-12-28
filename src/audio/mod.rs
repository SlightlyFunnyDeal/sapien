//! The sound: the game's cues, synthesized and played. Without a device to
//! play on, the game is silent.

mod performance;
mod synth;
#[cfg(test)]
mod tests;
mod tune;

use std::num::{NonZeroU16, NonZeroU32};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use bevy_app::{App, Plugin, PostUpdate};
use bevy_ecs::prelude::{MessageReader, NonSendMut};
use rodio::buffer::SamplesBuffer;
use rodio::{DeviceSinkBuilder, MixerDeviceSink};

use crate::game::{Cue, Music, Tune};
use performance::Performance;
use synth::{SAMPLE_RATE, Sounds};
use tune::Tunes;

const MONO: NonZeroU16 = NonZeroU16::new(1).expect("one is not zero");
const RATE: NonZeroU32 = NonZeroU32::new(SAMPLE_RATE).expect("the rate is not zero");

/// Plays the game's cues and its music.
///
/// In a terminal the device opens as this is added. Add it before the plugin
/// that takes over the screen: on a machine without a device, ALSA prints
/// warnings that would land on top of the game. In a page the device opens
/// with the first cue, because a browser keeps one silent that opens before
/// a key is pressed.
#[derive(Debug, Clone, Copy, Default)]
pub struct AudioPlugin;

impl Plugin for AudioPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Cue>();
        app.add_message::<Music>();
        app.insert_non_send(Speaker {
            sounds: Sounds::standard(),
            tunes: Tunes::standard(),
            playing: None,
            device: if cfg!(target_arch = "wasm32") {
                Device::Unopened
            } else {
                Device::open()
            },
        });
        app.add_systems(PostUpdate, (play, play_music));
    }
}

/// The effects and what plays them. The device is tied to its thread, so this
/// is not an ordinary resource.
struct Speaker {
    sounds: Sounds,
    tunes: Tunes,
    /// The tune that plays or is held, and its switch.
    playing: Option<(Tune, Arc<AtomicBool>)>,
    device: Device,
}

enum Device {
    Unopened,
    Open(MixerDeviceSink),
    /// There is none, or it refused.
    Missing,
}

impl Device {
    fn open() -> Self {
        // rodio prints what goes wrong, and the screen is the game's.
        let opened = DeviceSinkBuilder::from_default_device()
            .and_then(|device| device.with_error_callback(|_| {}).open_sink_or_fallback());
        opened.map_or(Self::Missing, |mut sink| {
            sink.log_on_drop(false);
            Self::Open(sink)
        })
    }

    /// The device, opened if it was not yet; none if there is none.
    fn ready(&mut self) -> Option<&MixerDeviceSink> {
        if matches!(self, Self::Unopened) {
            *self = Self::open();
        }
        match self {
            Self::Open(sink) => Some(sink),
            _ => None,
        }
    }
}

impl Speaker {
    /// Changes the music to `tune`, or holds it when that is none. The tune that
    /// was held goes on where it was. Any other starts from the beginning, while
    /// the one before it fades, and is returned to be played.
    fn change(&mut self, tune: Option<Tune>) -> Option<Performance> {
        if let Some((held, switch)) = &self.playing {
            let goes_on = tune == Some(*held);
            switch.store(goes_on, Ordering::Relaxed);
            if goes_on {
                return None;
            }
        }
        let tune = tune?;
        let (performance, switch) = Performance::new(self.tunes.of(tune).samples().clone());
        self.playing = Some((tune, switch));
        Some(performance)
    }
}

/// Plays the music asked for. Silence does not open the device, which a page
/// may only do once a key was pressed.
fn play_music(mut music: MessageReader<Music>, mut speaker: NonSendMut<Speaker>) {
    let Some(Music(tune)) = music.read().last().copied() else {
        return;
    };
    if matches!(speaker.device, Device::Missing) {
        return;
    }
    let Some(performance) = speaker.change(tune) else {
        return;
    };
    if let Some(sink) = speaker.device.ready() {
        sink.mixer().add(performance);
    }
}

/// Plays each cue over whatever is still sounding.
fn play(mut cues: MessageReader<Cue>, mut speaker: NonSendMut<Speaker>) {
    let speaker = &mut *speaker;
    for cue in cues.read() {
        if let Some(sink) = speaker.device.ready() {
            let samples = speaker.sounds.render(*cue);
            sink.mixer().add(SamplesBuffer::new(MONO, RATE, samples));
        }
    }
}
