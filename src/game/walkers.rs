//! The cat whose turn it is and the human that follows it, on the map and in
//! the port.

use bevy_app::{App, Startup};
use bevy_ecs::prelude::{Commands, Component, DetectChangesMut, Local, Query, Res, With, Without};
use bevy_transform::components::Transform;
use plurimus::bevy_camera::visibility::RenderLayers;
use plurimus::sprite::PixelBlock;

use super::art::{Art, CAT_HUNT, CAT_OUTSIDE, CAT_WALK, HUMAN_OUTSIDE, HUMAN_WALK, human_palette};
use super::layout::{COLONY, Layout, PORT, Screen};
use super::play::{Play, Walker};
use super::sprite::{self, SpriteSize};
use crate::sim::{Hands, Phase, SeatId};

/// How many ticks each walking frame shows.
pub(in crate::game) const STRIDE_TICKS: u64 = 4;
/// The size of a cat inside the base, in the rules' pixels.
pub(in crate::game) const CAT: (usize, usize) = (8, 11);
/// How far behind a cat a human follows in the base and out on the map, in the
/// rules' pixels.
const LEASHES: (f32, f32) = (10.0, 6.0);
/// Above the ground and everything standing on it.
pub(in crate::game) const CAT_Z: f32 = 2.0;
/// A human further down the screen than the cat is in front of it.
const BEHIND_Z: f32 = 1.5;
const BEFORE_Z: f32 = 2.5;

/// The cat. Its sprite is drawn facing left, so it is mirrored to face right.
#[derive(Component, Debug, Default)]
pub(in crate::game) struct Cat(Option<SeatId>);

/// The human on their way to a plot, also drawn facing the way they walk, and
/// what the cat had with it when last drawn and what they looked like.
#[derive(Component, Debug)]
pub(in crate::game) struct Human(Hands, usize);

/// The size and walking frame something was last drawn at.
#[derive(Component, Debug, Default)]
pub(in crate::game) struct Stride(Option<(SpriteSize, &'static str)>);

impl Stride {
    /// The rows of one of `frames` at `tick`, if they are not the ones last
    /// drawn.
    pub fn rows(
        &mut self,
        frames: [&'static str; 2],
        (size, tick): (SpriteSize, u64),
        is_walking: bool,
    ) -> Option<Vec<String>> {
        let frame = if is_walking {
            frames[(tick / STRIDE_TICKS) as usize % frames.len()]
        } else {
            frames[0]
        };
        let now = Some((size, frame));
        (self.0 != now).then(|| {
            self.0 = now;
            size.rows(frame)
        })
    }

    pub const fn is_shown(&self) -> bool {
        self.0.is_some()
    }

    /// Shows nothing, until the next rows.
    pub fn hide(&mut self, sprite: &mut PixelBlock) {
        if self.0.take().is_some() {
            sprite.rows.clear();
        }
    }
}

/// How many pixels wide and tall a cat inside the base is as drawn.
pub(in crate::game) const fn cat_size(size: SpriteSize) -> (usize, usize) {
    let factor = size.factor();
    (CAT.0 * factor, CAT.1 * factor)
}

fn spawn(mut commands: Commands) {
    // The first turn draws them.
    let body = || {
        (
            Stride::default(),
            PixelBlock::default(),
            Transform::default(),
            COLONY,
        )
    };
    commands.spawn((Cat::default(), body()));
    commands.spawn((Human(Hands::Empty, 0), body()));
}

/// The layer of the place a walker is in, so nobody in the base shows on the
/// map.
const fn layer(walker: Walker) -> RenderLayers {
    if walker.is_in_port { PORT } else { COLONY }
}

/// Where a sprite whose feet are at a place stands on screen. Feet keep their
/// place on the plot, so it is drawn up from there at whatever size it has.
pub(in crate::game) fn standing(
    feet: (f32, f32),
    sprite: &PixelBlock,
    z: f32,
    layout: &Layout,
) -> Transform {
    let size = sprite::size(&sprite.rows);
    let feet = (layout.scaled(feet.0), layout.scaled(feet.1));
    // Whole pixels: a sprite between two pixels can land on either.
    let at = (
        (feet.0 - size.0 as f32 / 2.0).floor(),
        (feet.1 - size.1 as f32).floor(),
    );
    layout.place(at, size, z)
}

/// Turns a sprite drawn facing left the way it walks. Straight up and down it
/// keeps facing the way it did.
pub(in crate::game) fn turn(sprite: &mut PixelBlock, step: f32) {
    let faces_right = if step == 0.0 {
        sprite.mirrored
    } else {
        step > 0.0
    };
    if sprite.mirrored != faces_right {
        sprite.mirrored = faces_right;
    }
}

/// Puts the cat whose turn it is where the rules have it, striding while it
/// moves.
pub(in crate::game) fn draw_cat(
    play: Res<Play>,
    art: Res<Art>,
    screen: Res<Screen>,
    mut cats: Query<(
        &mut Cat,
        &mut Stride,
        &mut Transform,
        &mut PixelBlock,
        &mut RenderLayers,
    )>,
) {
    let Some(layout) = screen.0 else {
        return;
    };
    let size = layout.sprites();
    for (mut cat, mut stride, mut transform, mut sprite, mut layers) in &mut cats {
        let Some(walker) = play.walker() else {
            stride.hide(&mut sprite);
            continue;
        };
        let palette = art.cat_palette(play.cat(walker.seat));
        if cat.0 != Some(walker.seat) || sprite.palette != palette {
            cat.0 = Some(walker.seat);
            sprite.palette = palette;
        }
        let is_walking = walker.step != (0, 0);
        let frames = if walker.is_in_port {
            CAT_WALK
        } else if walker.is_hunting {
            CAT_HUNT
        } else {
            CAT_OUTSIDE
        };
        if let Some(rows) = stride.rows(frames, (size, play.view().tick), is_walking) {
            sprite.rows = rows;
        }
        turn(&mut sprite, walker.step.0 as f32);
        layers.set_if_neq(layer(walker));
        transform.set_if_neq(standing(walker.feet, &sprite, CAT_Z, &layout));
    }
}

/// Where the human was when last drawn.
#[derive(Debug, Clone, Copy)]
pub(in crate::game) struct Trail {
    at: (f32, f32),
    is_in_port: bool,
}

/// Draws the human a cat has with it, a few steps behind wherever it goes.
pub(in crate::game) fn draw_human(
    (play, art, screen): (Res<Play>, Res<Art>, Res<Screen>),
    mut trail: Local<Option<Trail>>,
    cats: Query<&PixelBlock, (With<Cat>, Without<Human>)>,
    mut humans: Query<(
        &mut Human,
        &mut Stride,
        &mut Transform,
        &mut PixelBlock,
        &mut RenderLayers,
    )>,
) {
    let Some(layout) = screen.0 else {
        return;
    };
    let hands = match &play.view().phase {
        Phase::Turn(turn) => turn.hands,
        _ => Hands::Empty,
    };
    for (mut human, mut stride, mut transform, mut sprite, mut layers) in &mut humans {
        let (Some(walker), Hands::Human { job, upgrades, .. }) = (play.walker(), hands) else {
            stride.hide(&mut sprite);
            *trail = None;
            continue;
        };
        if (human.0, human.1) != (hands, play.faces().led()) {
            *human = Human(hands, play.faces().led());
            sprite.palette = human_palette(&art, play.faces().led(), job, upgrades);
        }
        let cat = walker.feet;
        let (frames, leash) = if walker.is_in_port {
            (HUMAN_WALK, LEASHES.0)
        } else {
            (HUMAN_OUTSIDE, LEASHES.1)
        };
        let behind = || {
            let faces_right = cats.iter().any(|cat| cat.mirrored);
            (cat.0 + if faces_right { -leash } else { leash }, cat.1)
        };
        let from = trail
            .filter(|trail| trail.is_in_port == walker.is_in_port)
            .map_or_else(behind, |trail| trail.at);
        let at = led(from, cat, leash);
        *trail = Some(Trail {
            at,
            is_in_port: walker.is_in_port,
        });
        let size = layout.sprites();
        let is_walking = at != from;
        if let Some(rows) = stride.rows(frames, (size, play.view().tick), is_walking) {
            sprite.rows = rows;
        }
        // Drawn facing right.
        turn(&mut sprite, from.0 - at.0);
        let z = if at.1 > cat.1 { BEFORE_Z } else { BEHIND_Z };
        layers.set_if_neq(layer(walker));
        transform.set_if_neq(standing(at, &sprite, z, &layout));
    }
}

/// Where someone who was at `from` follows a cat to: no further from it than
/// the leash is long.
fn led(from: (f32, f32), cat: (f32, f32), leash: f32) -> (f32, f32) {
    let (x, y) = (from.0 - cat.0, from.1 - cat.1);
    let distance = x.hypot(y);
    if distance <= leash {
        return from;
    }
    let share = leash / distance;
    (cat.0 + x * share, cat.1 + y * share)
}

pub(in crate::game) fn install(app: &mut App) {
    app.add_systems(Startup, spawn);
}
