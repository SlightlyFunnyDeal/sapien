//! The land rush's cursors: a box in each trader's suit colour round the plot
//! they point at. Boxes on one plot sit inside each other, this client's own
//! outermost. A plot for sale has a box of its own, which blinks. The box this
//! client looks round the map with is its own cursor again.

use bevy_app::{App, Startup};
use bevy_ecs::prelude::{Commands, Component, DetectChangesMut, Mut, Query, Res, Single, With};
use bevy_transform::components::Transform;
use plurimus::sprite::PixelBlock;

use super::art::Art;
use super::layout::{Layout, Screen};
use super::look::Look;
use super::play::{Play, SEAT};
use super::sprite::CLEAR;
use crate::sim::{PlotId, SeatId};

pub(in crate::game) const INK: char = '5';
/// Over the map.
const CURSOR_Z: f32 = 3.0;
/// How many ticks the box round a plot for sale is there, and then not.
const BLINK: u64 = 8;

/// The cursor of the trader in this seat.
#[derive(Component, Debug)]
pub(in crate::game) struct Cursor(SeatId);

/// The box round the plot for sale.
#[derive(Component, Debug)]
pub(in crate::game) struct ForSale;

fn spawn(mut commands: Commands, art: Res<Art>) {
    let mut sprite = PixelBlock::default();
    sprite.palette = vec![(INK, art.hall.clock.into())];
    commands.spawn((ForSale, sprite, Transform::default()));
    for seat in SeatId::ALL {
        commands.spawn((Cursor(seat), PixelBlock::default(), Transform::default()));
    }
}

/// A box `side` pixels across with lines `thick` pixels wide.
pub(in crate::game) fn outline(side: usize, thick: usize) -> Vec<String> {
    let is_edge = |at: usize| at < thick || at + thick >= side;
    let row = |y| {
        let ink = |x| if is_edge(x) || is_edge(y) { INK } else { CLEAR };
        (0..side).map(ink).collect()
    };
    (0..side).map(row).collect()
}

/// Puts each cursor where its trader points, for as long as they want a plot or
/// look at one.
pub(in crate::game) fn draw(
    (play, look): (Res<Play>, Res<Look>),
    art: Res<Art>,
    screen: Res<Screen>,
    mut cursors: Query<(&Cursor, &mut PixelBlock, &mut Transform)>,
) {
    let Some(layout) = screen.0 else {
        return;
    };
    let cursor = |seat: SeatId| {
        let looked = look.plot().filter(|_| seat == SEAT);
        looked.or_else(|| play.cursor(seat))
    };
    for (Cursor(seat), mut sprite, transform) in &mut cursors {
        let ink = (INK, art.suit(play.cat(*seat).suit).colour.into());
        if sprite.palette != [ink] {
            sprite.palette = vec![ink];
        }
        let plot = cursor(*seat);
        let rank = |seat: &SeatId| (*seat != SEAT, seat.0);
        let around = SeatId::ALL
            .iter()
            .filter(|other| rank(other) < rank(seat) && cursor(**other) == plot);
        surround(plot, around.count(), &layout, (sprite, transform));
    }
}

/// Puts a box round `plot` inside as many others as are `around` it, or
/// nowhere without a plot.
fn surround(
    plot: Option<PlotId>,
    around: usize,
    layout: &Layout,
    (mut sprite, mut transform): (Mut<PixelBlock>, Mut<Transform>),
) {
    let Some(plot) = plot else {
        if !sprite.rows.is_empty() {
            sprite.rows.clear();
        }
        return;
    };
    let side = usize::from(layout.plot);
    let thick = 2 * layout.sprites().factor();
    let inset = thick * around;
    let across = side - 2 * inset;
    if sprite.rows.len() != across {
        sprite.rows = outline(across, thick);
    }
    let corner = |at: u8| (usize::from(at) * side + inset) as f32;
    let corner = (corner(plot.column()), corner(plot.row()));
    transform.set_if_neq(layout.place(corner, (across, across), CURSOR_Z));
}

/// Draws the box round the plot for sale while the map shows it.
pub(in crate::game) fn draw_sale(
    play: Res<Play>,
    screen: Res<Screen>,
    sale: Single<(&mut PixelBlock, &mut Transform), With<ForSale>>,
) {
    let Some(layout) = screen.0 else {
        return;
    };
    let is_lit = |_: &PlotId| (play.view().tick / BLINK).is_multiple_of(2);
    surround(
        play.for_sale().filter(is_lit),
        0,
        &layout,
        sale.into_inner(),
    );
}

pub(in crate::game) fn install(app: &mut App) {
    app.add_systems(Startup, spawn);
}
