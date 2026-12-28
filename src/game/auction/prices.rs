//! The price beside each cat in our own letters, where the window has room
//! for them.

use bevy_app::{App, Startup};
use bevy_ecs::prelude::{Commands, Component, DetectChangesMut, Query, Res};
use bevy_transform::components::Transform;
use plurimus::sprite::PixelBlock;

use super::{beside, shown, track};
use crate::game::art::Art;
use crate::game::layout::{AUCTION, Screen};
use crate::game::letters::{self, INK};
use crate::game::play::Play;
use crate::game::sprite::SpriteSize;
use crate::sim::SeatId;

/// The price of the trader in a seat, and what it says now.
#[derive(Component, Debug)]
pub(super) struct Price(SeatId, Option<i32>);

/// In front of the cats.
const PRICE_Z: f32 = 8.5;

fn spawn(mut commands: Commands, art: Res<Art>) {
    for seat in SeatId::ALL {
        let mut sprite = PixelBlock::default();
        sprite.palette = vec![(INK, art.hall.text.into())];
        commands.spawn((Price(seat, None), sprite, Transform::default(), AUCTION));
    }
}

pub(super) fn draw(
    play: Res<Play>,
    screen: Res<Screen>,
    mut prices: Query<(&mut Price, &mut PixelBlock, &mut Transform)>,
) {
    let (Some(market), Some(layout)) = (play.market(), screen.0) else {
        return;
    };
    for (mut price, mut sprite, mut transform) in &mut prices {
        let Price(seat, said) = *price;
        let has_room = layout.sprites() == SpriteSize::Full;
        let now = shown(market, seat).filter(|_| has_room);
        if now != said {
            price.1 = now;
            sprite.rows = now.map_or_else(Vec::new, |now| letters::rows(&now.to_string()));
        }
        if now.is_some() {
            let size = (sprite.rows[0].len(), letters::HEIGHT);
            let line = track(&layout, play.height(seat).0.clamp(0.0, 1.0));
            let at = (beside(&layout, seat), line - (letters::HEIGHT / 2) as f32);
            transform.set_if_neq(layout.place(at, size, PRICE_Z));
        }
    }
}

pub(super) fn install(app: &mut App) {
    app.add_systems(Startup, spawn);
}
