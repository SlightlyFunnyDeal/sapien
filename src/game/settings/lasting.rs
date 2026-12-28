//! The settings from one run of the program to the next. They are kept as text
//! that names each, so a later version with more of them still reads it.

use bevy_app::{App, Startup};
use bevy_ecs::prelude::{Local, Res, ResMut};
use serde::{Deserialize, Serialize};

use super::Settings;
use crate::game::cue::Sound;
use crate::game::intro::Intro;
use crate::game::play::{Play, SPEEDS};
use crate::game::shelf::{Item, Storage};

/// Everything the settings' box changes, and whether the intro has been seen.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(in crate::game) struct Lasting {
    settings: Settings,
    bot_speed: u32,
    sound: Sound,
    has_seen_intro: bool,
}

/// Brings back what was kept, before anything is drawn or heard. What makes no
/// sense is left as it is at first.
fn recall(
    (mut settings, mut intro): (ResMut<Settings>, ResMut<Intro>),
    (mut play, mut sound): (ResMut<Play>, ResMut<Sound>),
    storage: Res<Storage>,
) {
    let bytes = storage.read(Item::Settings);
    let kept = bytes.and_then(|bytes| ron::de::from_bytes::<Lasting>(&bytes).ok());
    intro.is_due = storage.is_there() && !kept.is_some_and(|kept| kept.has_seen_intro);
    let Some(kept) = kept else { return };
    (*settings, *sound) = (kept.settings, kept.sound);
    if SPEEDS.contains(&kept.bot_speed) {
        play.speed = kept.bot_speed;
    }
}

/// Keeps the settings whenever one changes, in their box or in a game, and that the intro
/// has been seen.
pub(in crate::game) fn keep(
    (settings, intro): (Res<Settings>, Res<Intro>),
    (play, sound): (Res<Play>, Res<Sound>),
    mut storage: ResMut<Storage>,
    mut last: Local<Option<Lasting>>,
) {
    let now = Lasting {
        settings: *settings,
        bot_speed: play.speed,
        sound: *sound,
        has_seen_intro: !intro.is_due,
    };
    let has_changed = last.replace(now).is_some_and(|before| before != now);
    if has_changed && let Ok(text) = ron::to_string(&now) {
        storage.write(Item::Settings, text.as_bytes());
    }
}

pub(super) fn install(app: &mut App) {
    app.add_systems(Startup, recall);
}
