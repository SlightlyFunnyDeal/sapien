//! Whoever the traders deal with besides each other, at the left of the hall:
//! the store with its shelves, the ship that takes Nepeta off-world, or the plot
//! for sale.

use bevy_app::{App, Startup};
use bevy_ecs::prelude::{Commands, Component, DetectChangesMut, Query, Res};
use bevy_transform::components::Transform;
use plurimus::ratatui_core::style::Color;
use plurimus::sprite::PixelBlock;

use super::{STORE, drawn, track};
use crate::game::art::{self, Art, SHIP};
use crate::game::canvas::Canvas;
use crate::game::layout::{AUCTION, Screen};
use crate::game::play::Play;
use crate::game::sprite::{self, CLEAR, SpriteSize};
use crate::game::{colony, cursors, land};
use crate::sim::{Good, Lot, Market, Plot, PlotId, WorldId};

/// How many crates the shelves hold. The store may have more.
const CRATES: usize = 12;
const CRATES_A_SHELF: usize = 4;
/// How large the store is, in a small window's pixels.
const SIZE: (usize, usize) = (20, 22);

/// The letters it is drawn in: its boards, their lit edges, the dark behind the
/// crates, all three in `art.ron`, and the crates in their good's colour.
const BOARD: char = 'v';
const LIT: char = 'u';
const DARK: char = 'd';
const CRATE: char = 'c';

/// Behind the signs and the cats.
const STORE_Z: f32 = 1.0;

/// Who or what stands there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Dealer {
    /// The store, with this many crates on its shelves.
    Store(Good, usize),
    Ship,
    Plot(PlotId),
}

/// Who or what was last drawn there, and at which size.
#[derive(Component, Debug, Default)]
pub(super) struct Stand(Option<(Dealer, SpriteSize)>);

impl Dealer {
    fn at(market: &Market) -> Self {
        match market.lot {
            Lot::Plot(plot) => Self::Plot(plot),
            Lot::Good(_) if market.is_off_world => Self::Ship,
            Lot::Good(good) => Self::Store(good, (market.store.max(0) as usize).min(CRATES)),
        }
    }
}

/// The store's rows with `crates` of a good on its shelves, and their colours.
pub(in crate::game) fn shelves(
    art: &Art,
    size: SpriteSize,
    (good, crates): (Good, usize),
) -> (Vec<String>, Vec<(char, Color)>) {
    let unit = size.factor();
    let mut canvas = Canvas::blank((SIZE.0 * unit, SIZE.1 * unit), unit, size, CLEAR);
    let mut fill = |at: (usize, usize), size: (usize, usize), ink| {
        let scaled = |(x, y): (usize, usize)| (x * unit, y * unit);
        canvas.fill(scaled(at), scaled(size), ink);
    };
    fill((0, 0), (19, 14), BOARD);
    fill((1, 1), (17, 13), DARK);
    for shelf in 0..CRATES / CRATES_A_SHELF {
        fill((1, 4 + 4 * shelf), (17, 1), LIT);
    }
    for nth in 0..crates {
        let (across, down) = (nth % CRATES_A_SHELF, nth / CRATES_A_SHELF);
        fill((2 + 4 * across, 1 + 4 * down), (3, 3), CRATE);
    }
    // The counter in front.
    fill((0, 14), (20, 2), LIT);
    fill((0, 16), (20, 6), BOARD);
    let mut palette = art::palette(&art.store);
    palette.push((CRATE, art.jobs[good as usize].colour.into()));
    (canvas.into_rows(), palette)
}

/// The rows of a plot in the box the map has round it, and their colours.
fn for_sale(
    (art, world): (&Art, WorldId),
    size: SpriteSize,
    plot: (Plot, bool),
) -> (Vec<String>, Vec<(char, Color)>) {
    let rows = colony::plot_rows(size, world, plot, None);
    let across = rows.len();
    let mut canvas = Canvas::blank((across, across), across, size, CLEAR);
    canvas.paint((0, 0), &rows, None);
    canvas.paint((0, 0), &cursors::outline(across, 2 * size.factor()), None);
    let mut palette = colony::palette(art, world);
    palette.push((cursors::INK, art.hall.clock.into()));
    (canvas.into_rows(), palette)
}

/// Draws the store, the ship or the plot again when it is another one or its
/// shelves have changed.
pub(super) fn draw(
    play: Res<Play>,
    (art, screen): (Res<Art>, Res<Screen>),
    mut stands: Query<(&mut Stand, &mut PixelBlock, &mut Transform)>,
) {
    let (Some(market), Some(layout)) = (play.market(), screen.0) else {
        return;
    };
    let size = layout.sprites();
    let now = (Dealer::at(market), size);
    for (mut stand, mut sprite, mut transform) in &mut stands {
        if stand.0 != Some(now) {
            stand.0 = Some(now);
            (sprite.rows, sprite.palette) = match now.0 {
                Dealer::Store(good, crates) => shelves(&art, size, (good, crates)),
                Dealer::Ship => (size.rows(SHIP), art::palette(&art.ship)),
                Dealer::Plot(plot) => for_sale(
                    (&art, play.view().colony.world),
                    size,
                    land::plot(plot, &play),
                ),
            };
        }
        let (width, height) = sprite::size(&sprite.rows);
        let room = drawn(&layout, STORE.into()) as usize;
        let left = room.saturating_sub(width) / 2;
        let top = track(&layout, 0.5) - (height / 2) as f32;
        transform.set_if_neq(layout.place((left as f32, top), (width, height), STORE_Z));
    }
}

fn spawn(mut commands: Commands) {
    let sprite = (PixelBlock::default(), Transform::default());
    commands.spawn((Stand::default(), sprite, AUCTION));
}

pub(super) fn install(app: &mut App) {
    app.add_systems(Startup, spawn);
}
