//! Whispers: a small bubble that shows now and then over each plot whose human
//! plots, in the colour of the colony's mood. Where they don't carry it shows for as
//! long as one's cat is near, as it would be past before the next.

use std::time::Duration;

use bevy_app::{App, Startup};
use bevy_ecs::prelude::{Commands, Component, DetectChangesMut, Query, Res};
use bevy_time::Time;
use bevy_transform::components::Transform;
use plurimus::sprite::PixelBlock;

use super::art::{Art, WHISPER};
use super::layout::Screen;
use super::play::Play;
use super::sprite::{self, SpriteSize};
use crate::sim::{Mood, Phase, PlotId};

/// How often a plot whispers, for how long, and how much later than the plot
/// before it. In real time, so faster bots' turns leave the bubbles be.
const EVERY: u128 = 4000;
const FOR: u128 = 1000;
const APART: u128 = 1300;

/// Where the bubble sits inside a plot, in the rules' pixels: right of the
/// job's icon and under an upgrade's mark.
pub(in crate::game) const PLACE: (usize, usize) = (10, 6);
/// Over the map, and under everyone who walks on it.
const WHISPER_Z: f32 = 1.0;

/// The bubble of a plot, and how it was last drawn, if it shows.
#[derive(Component, Debug)]
pub(in crate::game) struct Whisper(PlotId, Option<(SpriteSize, Mood)>);

/// Whether a plotter on `plot` is heard at this moment.
fn is_heard(plot: PlotId, now: Duration) -> bool {
    (now.as_millis() + APART * u128::from(plot.0)) % EVERY < FOR
}

fn spawn(mut commands: Commands) {
    for plot in PlotId::all() {
        let sprite = (PixelBlock::default(), Transform::default());
        commands.spawn((Whisper(plot, None), sprite));
    }
}

/// Shows each plotter's bubble while it is heard, as long as the land rush or
/// the turns are on.
pub(in crate::game) fn draw(
    (play, art): (Res<Play>, Res<Art>),
    (screen, time): (Res<Screen>, Res<Time>),
    mut whispers: Query<(&mut Whisper, &mut PixelBlock, &mut Transform)>,
) {
    let Some(layout) = screen.0 else {
        return;
    };
    let view = play.view();
    let is_on = matches!(view.phase, Phase::LandRush(_) | Phase::Turn(_));
    let carries = play.rules().unrest.earshot.is_none();
    for (mut whisper, mut sprite, mut transform) in &mut whispers {
        let plot = whisper.0;
        let is_due = !carries || is_heard(plot, time.elapsed());
        let shows = is_on && view.colony.plot(plot).is_plotting() && is_due;
        let now = shows.then_some((layout.sprites(), view.colony.mood));
        if whisper.1 != now {
            whisper.1 = now;
            sprite.rows = now.map_or_else(Vec::new, |(size, _)| size.rows(WHISPER));
            sprite.palette = art.whisper.palette(view.colony.mood);
        }
        if shows {
            let corner = layout.within(plot, PLACE);
            transform.set_if_neq(layout.place(corner, sprite::size(&sprite.rows), WHISPER_Z));
        }
    }
}

pub(in crate::game) fn install(app: &mut App) {
    app.add_systems(Startup, spawn);
}
