//! The salvage beacon on the map: a mast on its plot, whose lamp goes on and off.

use bevy_app::{App, Startup};
use bevy_ecs::prelude::{Commands, Component, DetectChangesMut, Res, Single};
use bevy_time::Time;
use bevy_transform::components::Transform;
use plurimus::sprite::PixelBlock;

use super::art::{Art, BEACON};
use super::layout::Screen;
use super::play::Play;
use super::sprite::{self, SpriteSize};

/// How long the lamp is on, and then off. In real time, so faster bots' turns
/// don't make it flicker.
const BLINK: u128 = 400;
/// Where it stands inside a plot, in the rules' pixels: in the corner that an
/// owned plot leaves free.
const PLACE: (usize, usize) = (10, 9);
/// Over the map, and under everyone who walks on it.
const BEACON_Z: f32 = 1.0;

/// The beacon, and how it was last drawn: how large, and whether lit.
#[derive(Component, Debug)]
pub(in crate::game) struct Beacon(Option<(SpriteSize, bool)>);

fn spawn(mut commands: Commands) {
    let sprite = (PixelBlock::default(), Transform::default());
    commands.spawn((Beacon(None), sprite));
}

/// Shows the beacon while there is one to fetch.
pub(in crate::game) fn draw(
    (play, art): (Res<Play>, Res<Art>),
    (screen, time): (Res<Screen>, Res<Time>),
    beacon: Single<(&mut Beacon, &mut PixelBlock, &mut Transform)>,
) {
    let Some(layout) = screen.0 else {
        return;
    };
    let (mut beacon, mut sprite, mut transform) = beacon.into_inner();
    let plot = play.view().colony.beacon;
    let is_lit = (time.elapsed().as_millis() / BLINK).is_multiple_of(2);
    let now = plot.map(|_| (layout.sprites(), is_lit));
    if beacon.0 != now {
        beacon.0 = now;
        sprite.rows = now.map_or_else(Vec::new, |(size, _)| size.rows(BEACON));
        sprite.palette = art.beacon.palette(is_lit);
    }
    if let Some(plot) = plot {
        let corner = layout.within(plot, PLACE);
        transform.set_if_neq(layout.place(corner, sprite::size(&sprite.rows), BEACON_Z));
    }
}

pub(in crate::game) fn install(app: &mut App) {
    app.add_systems(Startup, spawn);
}
