//! What an event looks like: a scene for each, on the map or in the base, for as
//! long as it is told. Each depends only on what the rules say and how far along
//! it is, so it waits in a pause and ends when the phase is skipped.

pub(in crate::game) mod acts;
pub(in crate::game) mod belt;
pub(in crate::game) mod cast;
mod cover;
pub(in crate::game) mod ground;
pub(in crate::game) mod ice;

use super::play::Play;
use crate::sim::{ColonyEvent, Happening, Phase};

/// The scene that is on, or what it leaves on the map until the harvest is in.
#[derive(Debug, Clone, Copy)]
pub(in crate::game) struct Scene<'a> {
    pub happening: &'a Happening,
    /// Whether there is Nepeta for a rock to lay open.
    pub has_nepeta: bool,
    /// How far along it is, from 0 to 1. At 1 it is over.
    pub done: f32,
}

impl Scene<'_> {
    pub const fn event(&self) -> ColonyEvent {
        self.happening.event
    }

    /// How much of the part from `start` to `end` is over, from 0 to 1.
    pub fn part(&self, start: f32, end: f32) -> f32 {
        ((self.done - start) / (end - start)).clamp(0.0, 1.0)
    }

    /// The same while the part that starts then and is this long is on.
    pub fn during(&self, start: f32, length: f32) -> Option<f32> {
        let part = self.part(start, start + length);
        (part > 0.0 && part < 1.0).then_some(part)
    }
}

/// Whether a scene inside the base is on.
pub(in crate::game) fn is_inside(play: &Play) -> bool {
    scene(play).is_some_and(|it| it.event() == ColonyEvent::HumanHoliday && it.done < 1.0)
}

/// The scene to draw now, if there is one.
pub(in crate::game) fn scene(play: &Play) -> Option<Scene<'_>> {
    let view = play.view();
    let happening = view.colony.happening.as_ref()?;
    let done = match view.phase {
        Phase::Happening {
            scene: left @ 1.., ..
        } => {
            let ticks = f32::from(play.rules().events.ticks.max(1));
            let now = 1.0 - f32::from(left) / ticks;
            play.between(now - 1.0 / ticks, now).max(0.0)
        }
        // What a jailbreak starts comes before the harvest.
        Phase::Happening { .. } | Phase::Production(_) | Phase::Uprising(_) => 1.0,
        _ => return None,
    };
    let has_nepeta = play.rules().has_nepeta;
    Some(Scene {
        happening,
        has_nepeta,
        done,
    })
}
