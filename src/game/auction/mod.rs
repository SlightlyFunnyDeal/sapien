//! The auction: buyers walk up from the bottom and sellers down from the top,
//! each in a column, and what their line touches is their price.
//!
//! `hall` draws the room and the cats, `store` whoever deals with them, `signs`
//! the text in it, and `prices` the numbers beside the cats in a large window.

mod hall;
mod prices;
mod signs;
mod store;

#[cfg(test)]
pub(in crate::game) use signs::Sign;
pub(in crate::game) use signs::{bidding, message};
pub(in crate::game) use store::shelves;

use bevy_app::App;
use bevy_ecs::schedule::{IntoScheduleConfigs, ScheduleConfigs};
use bevy_ecs::system::ScheduleSystem;

use super::layout::Layout;
use super::play::SEAT;
use super::walkers::cat_size;
use crate::sim::{Market, SeatId, credits};

// Where things stand, in the rules' pixels: 144 across and 80 down.

/// The store's column, at the left edge.
const STORE: u16 = 20;
/// Each trader's column.
const COLUMN: u16 = 28;
/// Where sellers wait, above the track. The highest price is at its foot.
const WAITING: u16 = 16;
/// The track, from the highest price in view to the lowest.
const TRACK: u16 = 42;
/// How far below the track the columns' names and numbers start, leaving
/// room for a waiting buyer.
const FOOTER: u16 = 16;

/// A distance in the rules' pixels, in whole pixels as drawn.
fn drawn(layout: &Layout, pixels: f32) -> f32 {
    layout.scaled(pixels).floor()
}

/// The left edge of a trader's column, in pixels as drawn.
fn column(layout: &Layout, seat: SeatId) -> f32 {
    drawn(layout, f32::from(STORE + COLUMN * u16::from(seat.0)))
}

/// The middle of a trader's column, in pixels as drawn.
pub(in crate::game) fn middle(layout: &Layout, seat: SeatId) -> f32 {
    column(layout, seat) + drawn(layout, f32::from(COLUMN) / 2.0)
}

/// Where a trader's price starts, right of their cat, in pixels as drawn.
fn beside(layout: &Layout, seat: SeatId) -> f32 {
    middle(layout, seat) + (cat_size(layout.sprites()).0 / 2 + 2) as f32
}

/// Where a height on the track is, in pixels as drawn from the top of the
/// world view.
fn track(layout: &Layout, height: f32) -> f32 {
    drawn(
        layout,
        f32::from(WAITING) + f32::from(TRACK) * (1.0 - height),
    )
}

/// The price beside a trader's cat, in credits, or `None` while they wait outside.
/// At the store's line this client's is what the store makes of it for them.
pub(in crate::game) fn shown(market: &Market, seat: SeatId) -> Option<i32> {
    let line = market.offer(seat)?;
    let side = market.trader(seat).side;
    Some(if seat == SEAT {
        market.price_at(seat, side, line)
    } else {
        credits(line)
    })
}

/// Draws the auction while a market is on.
pub(in crate::game) fn draw() -> ScheduleConfigs<ScheduleSystem> {
    (
        hall::draw_room,
        store::draw,
        hall::draw_cats,
        prices::draw,
        signs::write,
    )
        .into_configs()
}

pub(in crate::game) fn install(app: &mut App) {
    hall::install(app);
    store::install(app);
    prices::install(app);
    signs::install(app);
}
