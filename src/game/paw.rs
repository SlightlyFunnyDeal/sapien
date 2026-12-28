//! The paw print that blinks in the corner of the world view while the game waits for this
//! player to go on.

use bevy_app::{App, Startup};
use bevy_ecs::prelude::{Commands, Component, DetectChangesMut, Res, Single};
use bevy_time::Time;
use bevy_transform::components::Transform;
use plurimus::sprite::PixelBlock;

use super::art::{Art, PAW};
use super::canvas::Canvas;
use super::clock::{self, CLOCK_Z};
use super::layout::{PLOT, Screen, everywhere};
use super::menu::Menu;
use super::pause::Open;
use super::play::{Play, SEAT};
use super::sprite::{self, CLEAR, SpriteSize};
use crate::sim::{Phase, Suit};

const INK: char = 'a';
const EDGE: char = 'k';
/// For how many milliseconds it is there, and then not. In real time, like the beacon's lamp.
const BLINK: u128 = 600;

/// The paw, and how it was last drawn: how large, and in whose suit's colour.
#[derive(Component, Debug)]
pub(in crate::game) struct Paw(Option<(SpriteSize, Suit)>);

fn spawn(mut commands: Commands) {
    let sprite = (PixelBlock::default(), Transform::default());
    commands.spawn((Paw(None), sprite, everywhere()));
}

/// Whether nothing on screen moves by itself any more, and this player has not gone on.
fn is_awaited(play: &Play) -> bool {
    let view = play.view();
    match view.phase {
        Phase::Over => play.humans().is_some() && view.people[usize::from(SEAT.0)],
        _ => view.phase.left_to_read().is_some() && view.awaits(SEAT),
    }
}

/// The paw with an edge round it, so that it shows on any ground.
fn edged(size: SpriteSize) -> Vec<String> {
    let (paw, one) = (size.rows(PAW), size.factor());
    let (wide, tall) = sprite::size(&paw);
    let all = (wide + 2 * one, tall + 2 * one);
    let mut canvas = Canvas::blank(all, PLOT.into(), size, CLEAR);
    for at in (0..=2 * one).flat_map(|y| (0..=2 * one).map(move |x| (x, y))) {
        canvas.paint(at, &paw, Some(EDGE));
    }
    canvas.paint((one, one), &paw, None);
    canvas.into_rows()
}

/// Blinks while the game waits for this player and nothing lies over it.
pub(in crate::game) fn draw(
    (play, art): (Res<Play>, Res<Art>),
    (menu, open): (Res<Menu>, Res<Open>),
    (screen, time): (Res<Screen>, Res<Time>),
    paw: Single<(&mut Paw, &mut PixelBlock, &mut Transform)>,
) {
    let Some(layout) = screen.0 else {
        return;
    };
    let (mut paw, mut sprite, mut transform) = paw.into_inner();
    let is_seen = *menu == Menu::Playing && !open.is_open() && is_awaited(&play);
    let is_on = (time.elapsed().as_millis() / BLINK).is_multiple_of(2);
    let now = (is_seen && is_on).then(|| (layout.sprites(), play.cat(SEAT).suit));
    if paw.0 != now {
        paw.0 = now;
        sprite.rows = now.map_or_else(Vec::new, |(size, _)| edged(size));
        let suit = art.suit(play.cat(SEAT).suit).colour.into();
        sprite.palette = vec![(INK, suit), (EDGE, art.summary.floor.into())];
    }
    let (wide, tall) = sprite::size(&sprite.rows);
    let (width, height) = layout.pixels();
    // Beside the clock's bar and as far in front, with a pixel left free there and below.
    let gap = layout.sprites().factor();
    let left = width.saturating_sub(clock::width(&layout) + gap + wide);
    let top = height.saturating_sub(gap + tall);
    transform.set_if_neq(layout.place((left as f32, top as f32), (wide, tall), CLOCK_Z));
}

pub(in crate::game) fn install(app: &mut App) {
    app.add_systems(Startup, spawn);
}
