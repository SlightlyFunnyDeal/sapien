//! The clock every timed phase shows: a bar down the right edge of the world
//! view that shrinks as time runs out.

use bevy_app::{App, Startup};
use bevy_ecs::prelude::{Commands, Component, DetectChangesMut, Query, Res, With};
use bevy_transform::components::Transform;
use plurimus::sprite::PixelBlock;

use super::art::Art;
use super::layout::{Layout, Screen, everywhere};
use super::play::Play;

const INK: char = 'x';
/// In front of everything but text.
pub(in crate::game) const CLOCK_Z: f32 = 9.0;

/// The bar.
#[derive(Component, Debug)]
pub(in crate::game) struct Clock;

fn spawn(mut commands: Commands, art: Res<Art>) {
    let mut bar = PixelBlock::default();
    bar.palette = vec![(INK, art.hall.clock.into())];
    commands.spawn((Clock, bar, Transform::default(), everywhere()));
}

/// How many pixels wide the bar is.
pub(in crate::game) const fn width(layout: &Layout) -> usize {
    2 * layout.sprites().factor()
}

/// Draws as much of the bar as there is time left, from the bottom up.
pub(in crate::game) fn draw(
    play: Res<Play>,
    screen: Res<Screen>,
    mut bars: Query<(&mut PixelBlock, &mut Transform), With<Clock>>,
) {
    let Some(layout) = screen.0 else {
        return;
    };
    let wide = width(&layout);
    let all = f32::from(layout.world.height * 2);
    let tall = play.time_left().map_or(0.0, |share| (share * all).ceil());
    let size = (wide, tall as usize);
    for (mut bar, mut transform) in &mut bars {
        if bar.rows.len() != size.1 || bar.rows.first().is_some_and(|row| row.len() != wide) {
            bar.rows = vec![INK.to_string().repeat(wide); size.1];
        }
        let at = (f32::from(layout.world.width) - wide as f32, all - tall);
        transform.set_if_neq(layout.place(at, size, CLOCK_Z));
    }
}

pub(in crate::game) fn install(app: &mut App) {
    app.add_systems(Startup, spawn);
}
