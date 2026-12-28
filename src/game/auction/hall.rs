//! The room and the cats in it.

use bevy_app::{App, Startup};
use bevy_ecs::prelude::{Commands, Component, DetectChangesMut, Query, Res};
use bevy_transform::components::Transform;
use plurimus::ratatui_core::style::Color;
use plurimus::sprite::PixelBlock;

use super::{COLUMN, FOOTER, TRACK, WAITING, column, drawn, middle, track};
use crate::game::art::{Art, CAT_WALK};
use crate::game::canvas::Canvas;
use crate::game::layout::{AUCTION, Layout, Screen};
use crate::game::play::Play;
use crate::game::sprite::{self, CLEAR};
use crate::game::walkers::{CAT, Stride, cat_size};
use crate::sim::{Market, SEATS, SeatId, Side};

const INK: char = 'x';
/// What parts the traders' columns, and the foot of the wall behind them.
const SEAM: char = 's';
const EDGE: char = 'e';
/// How long a dash of the store's lines is, and the gap after it, in the
/// rules' pixels.
const DASH: usize = 2;

/// The room itself.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Fixture {
    Floor,
    /// The line the store sells at.
    Sells,
    /// The line the store buys at.
    Buys,
}

/// The cat of the trader in this seat.
#[derive(Component, Debug)]
pub(super) struct Trading(SeatId);

fn spawn(mut commands: Commands, art: Res<Art>) {
    let solid = |colour: Color| vec![(INK, colour)];
    let fixtures = [
        (
            Fixture::Floor,
            vec![
                (INK, art.hall.floor.into()),
                (SEAM, art.hall.seam.into()),
                (EDGE, art.hall.edge.into()),
            ],
        ),
        (Fixture::Sells, solid(art.hall.sells.into())),
        (Fixture::Buys, solid(art.hall.buys.into())),
    ];
    for (fixture, palette) in fixtures {
        let mut sprite = PixelBlock::default();
        sprite.palette = palette;
        commands.spawn((fixture, sprite, Transform::default(), AUCTION));
    }
    for seat in SeatId::ALL {
        let mut sprite = PixelBlock::default();
        // Drawn facing left, and turned so they all face the middle.
        sprite.mirrored = usize::from(seat.0) < SEATS / 2;
        let cat = (Trading(seat), Stride::default());
        commands.spawn((cat, sprite, Transform::default(), AUCTION));
    }
}

/// Draws the room again when its size changes, and the lines as the market
/// does.
pub(super) fn draw_room(
    play: Res<Play>,
    screen: Res<Screen>,
    mut fixtures: Query<(&Fixture, &mut PixelBlock, &mut Transform)>,
) {
    let (Some(market), Some(layout)) = (play.market(), screen.0) else {
        return;
    };
    for (fixture, mut sprite, mut transform) in &mut fixtures {
        let (size, at) = fixture.stand(market, &layout);
        if size != sprite::size(&sprite.rows) {
            sprite.rows = fixture.rows(size, &layout);
        }
        // The store and the signs go between them.
        let z = if *fixture == Fixture::Floor { 0.0 } else { 2.0 };
        transform.set_if_neq(layout.place(at, size, z));
    }
}

impl Fixture {
    /// How large it is, and where its top-left corner goes, in pixels.
    fn stand(self, market: &Market, layout: &Layout) -> ((usize, usize), (f32, f32)) {
        let unit = layout.sprites().factor();
        let pixels = |rules: u16| drawn(layout, rules.into()) as usize;
        let line = |price: Option<i32>, height: f32| {
            let width = price.map_or(0, |_| pixels(COLUMN) * SEATS);
            let at = (column(layout, SeatId::FIRST), track(layout, height));
            ((width, unit), at)
        };
        match self {
            Self::Floor => (layout.pixels(), (0.0, 0.0)),
            Self::Sells => line(market.store_ask(), 1.0),
            Self::Buys => line(market.store_bid(), 0.0),
        }
    }

    /// Its pixels at `size`.
    fn rows(self, (width, height): (usize, usize), layout: &Layout) -> Vec<String> {
        if self == Self::Floor {
            return floor(layout);
        }
        let dash = DASH * layout.sprites().factor();
        let ink = |x: usize| {
            if (x / dash).is_multiple_of(2) {
                INK
            } else {
                CLEAR
            }
        };
        vec![(0..width).map(ink).collect(); height]
    }
}

/// The floor, flat wherever the terminal's own text goes, with a seam either side of each
/// trader's column.
fn floor(layout: &Layout) -> Vec<String> {
    let mut canvas = Canvas::new(layout, INK);
    let (width, unit) = (canvas.pixels[0].len(), canvas.unit);
    canvas.fill((0, 0), (width, unit), EDGE);
    let (top, foot) = (track(layout, 1.0) as usize, track(layout, 0.0) as usize);
    let columns = SeatId::ALL.map(|seat| column(layout, seat));
    let last = columns[SEATS - 1] + drawn(layout, COLUMN.into());
    for left in columns.into_iter().chain([last]) {
        canvas.fill((left as usize, top), (unit, foot - top), SEAM);
    }
    canvas.into_rows()
}

/// Puts each cat at its line: a buyer's ears touch it from below, and a
/// seller's feet from above.
pub(super) fn draw_cats(
    play: Res<Play>,
    art: Res<Art>,
    screen: Res<Screen>,
    mut cats: Query<(&Trading, &mut Stride, &mut PixelBlock, &mut Transform)>,
) {
    for (Trading(seat), _, mut sprite, _) in &mut cats {
        let palette = art.cat_palette(play.cat(*seat));
        if sprite.palette != palette {
            sprite.palette = palette;
        }
    }
    let (Some(market), Some(layout)) = (play.market(), screen.0) else {
        return;
    };
    let sprites = layout.sprites();
    let size = cat_size(sprites);
    for (Trading(seat), mut stride, mut sprite, mut transform) in &mut cats {
        let (height, is_walking) = play.height(*seat);
        if let Some(rows) = stride.rows(CAT_WALK, (sprites, play.view().tick), is_walking) {
            sprite.rows = rows;
        }
        let line = track(&layout, height.clamp(-OUTSIDE, 1.0 + OUTSIDE));
        let top = match market.trader(*seat).side {
            Side::Buy => line + sprites.factor() as f32,
            Side::Sell => line - size.1 as f32,
        };
        let at = (middle(&layout, *seat) - (size.0 / 2) as f32, top);
        transform.set_if_neq(layout.place(at, size, CAT_Z));
    }
}

/// In front of the room.
const CAT_Z: f32 = 8.0;

/// How far outside the track a trader without an offer is drawn, however
/// much a credit is there: a pixel, which the room above and below allows.
const OUTSIDE: f32 = 1.0 / TRACK as f32;

const _: () = assert!(WAITING as usize > CAT.1 && FOOTER as usize > CAT.1 + 1);

pub(super) fn install(app: &mut App) {
    app.add_systems(Startup, spawn);
}
