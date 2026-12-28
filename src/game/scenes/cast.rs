//! The sprites of a scene: ships, crates, and humans with what they carry.

use bevy_app::{App, Startup};
use bevy_ecs::prelude::{Commands, Component, DetectChangesMut, Query, Res};
use bevy_transform::components::Transform;
use plurimus::bevy_camera::visibility::RenderLayers;
use plurimus::ratatui_core::style::Color;
use plurimus::sprite::PixelBlock;

use super::acts::{self, Looks, Part, Props};
use crate::game::art::{
    self, Art, CRATE, HUMAN_OUTSIDE, HUMAN_WALK, MUG, ROCK, SHARD, SHIP, SIGN, human_palette,
};
use crate::game::layout::{COLONY, PORT, Screen};
use crate::game::play::Play;
use crate::game::scenes;
use crate::game::walkers::{CAT_Z, STRIDE_TICKS, Stride, standing};
use crate::sim::{Good, Phase, PlotId, View};

/// The most sprites a scene needs: eleven on holiday with seven mugs.
const PARTS: usize = 18;

/// What the store and the Depot held before the event that is on.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(in crate::game) struct Stock {
    alloy: i32,
    depot: i32,
}

/// One sprite of a scene, and what it last showed.
#[derive(Component, Debug)]
pub(in crate::game) struct Actor(usize, Option<Looks>);

fn spawn(mut commands: Commands) {
    for index in 0..PARTS {
        commands.spawn((
            Actor(index, None),
            Stride::default(),
            PixelBlock::default(),
            Transform::default(),
            COLONY,
        ));
    }
}

impl Stock {
    /// Takes stock until something happens, which changes it at once.
    pub fn take(&mut self, view: &View) {
        if !matches!(view.phase, Phase::Happening { .. }) {
            *self = Self {
                alloy: view.colony.store[Good::Alloy as usize],
                depot: view.colony.depot,
            };
        }
    }
}

impl Looks {
    const fn frames(self) -> [&'static str; 2] {
        match self {
            Self::Ship | Self::Raider => [SHIP; 2],
            Self::Crate => [CRATE; 2],
            Self::Sign => [SIGN; 2],
            Self::Mug => [MUG; 2],
            Self::Rock => [ROCK; 2],
            Self::Shard => [SHARD; 2],
            Self::Outside(..) => HUMAN_OUTSIDE,
            Self::Inside(..) => HUMAN_WALK,
        }
    }

    /// Whose face it has, which sets the foot they start on.
    const fn face(self) -> usize {
        match self {
            Self::Outside(face, _) | Self::Inside(face, _) => face,
            _ => 0,
        }
    }

    fn palette(self, art: &Art) -> Vec<(char, Color)> {
        match self {
            Self::Ship => art::palette(&art.ship),
            Self::Raider => art::palette(&art.scenes.raider),
            Self::Crate | Self::Sign | Self::Mug | Self::Rock | Self::Shard => {
                art::palette(&art.scenes.props)
            }
            Self::Outside(face, worker) | Self::Inside(face, worker) => {
                let upgrades = worker.map_or(0, |worker| worker.upgrades);
                human_palette(art, face, worker.map(|worker| worker.job), upgrades)
            }
        }
    }
}

/// Everything on the stage, if a scene with a cast is on.
fn on_stage(play: &Play) -> Vec<Part> {
    let Some(scene) = scenes::scene(play).filter(|scene| scene.done < 1.0) else {
        return Vec::new();
    };
    let (colony, stock) = (&play.view().colony, play.stock());
    let at_work = PlotId::all().zip(&colony.plots);
    let props = Props {
        port: colony.port,
        alloy: stock.alloy,
        depot: stock.depot,
        refilled: colony.depot,
        workers: at_work
            .filter_map(|(id, plot)| Some((play.faces().on(id), plot.human?)))
            .collect(),
    };
    acts::parts(scene, &props)
}

pub(in crate::game) fn draw(
    (play, art, screen): (Res<Play>, Res<Art>, Res<Screen>),
    mut actors: Query<(
        &mut Actor,
        &mut Stride,
        &mut PixelBlock,
        &mut Transform,
        &mut RenderLayers,
    )>,
) {
    let Some(layout) = screen.0 else {
        return;
    };
    let parts = on_stage(&play);
    let place = if scenes::is_inside(&play) {
        PORT
    } else {
        COLONY
    };
    for (mut actor, mut stride, mut sprite, mut transform, mut layer) in &mut actors {
        let Some(part) = parts.get(actor.0) else {
            stride.hide(&mut sprite);
            continue;
        };
        if actor.1 != Some(part.looks) {
            actor.1 = Some(part.looks);
            sprite.palette = part.looks.palette(&art);
        }
        let tick = play.view().tick + part.looks.face() as u64 * STRIDE_TICKS;
        let now = (layout.sprites(), tick);
        if let Some(rows) = stride.rows(part.looks.frames(), now, part.is_walking) {
            sprite.rows = rows;
        }
        if sprite.mirrored != part.is_turned {
            sprite.mirrored = part.is_turned;
        }
        layer.set_if_neq(place.clone());
        let z = CAT_Z + actor.0 as f32 / 100.0;
        transform.set_if_neq(standing(part.feet, &sprite, z, &layout));
    }
}

pub(in crate::game) fn install(app: &mut App) {
    app.add_systems(Startup, spawn);
}
