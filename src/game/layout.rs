//! Where the world view and the lines above and below it sit in the window,
//! how large the world is drawn, and the camera that shows it.

use bevy_app::{App, Startup};
use bevy_ecs::prelude::{
    Commands, Component, DetectChanges, DetectChangesMut, Query, Res, ResMut, Resource, With,
};
use bevy_transform::components::Transform;
use plurimus::bevy_camera::Camera;
use plurimus::bevy_camera::visibility::RenderLayers;
use plurimus::ratatui_core::layout::Rect;
use plurimus::render::TerminalCamera;
use plurimus::terminal::{CellSize, TerminalSize};

use super::hud;
use super::look::Look;
use super::menu::Menu;
use super::play::Play;
use super::port;
use super::ship;
use super::sprite::SpriteSize;
use crate::sim::{self, Phase, PlotId};

/// The side of a plot in the rules' pixels, and the smallest it is drawn.
pub(in crate::game) const PLOT: u16 = sim::PLOT as u16;
/// The map's columns and rows of plots.
pub(in crate::game) const GRID: (u16, u16) = (sim::COLUMNS as u16, sim::ROWS as u16);

/// The smallest window the game plays in, columns then rows: the world view
/// with a line of text above it and one below. A cell is one pixel wide and
/// two tall.
pub const MINIMUM: (u16, u16) = (GRID.0 * PLOT, GRID.1 * PLOT / 2 + 2);

/// The smallest window that shows sprites as drawn and all text in our letters.
pub const LARGE: (u16, u16) = (GRID.0 * 2 * PLOT, GRID.1 * PLOT + 2 * BAND);

/// The cells every screen draws into, in the middle of the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::game) struct Layout {
    /// The line above the world view.
    pub top: Rect,
    pub world: Rect,
    /// The line below the world view.
    pub bottom: Rect,
    /// The side of a plot as drawn, in pixels.
    pub plot: u16,
}

impl Layout {
    /// Whether sprites are shown as drawn and every piece of text is in our
    /// letters, with the lines as bands of them. Only a large window has
    /// plots of 32 pixels or more.
    pub const fn is_large(&self) -> bool {
        self.plot >= 2 * PLOT
    }

    /// The size sprites are shown at.
    pub const fn sprites(&self) -> SpriteSize {
        if self.is_large() {
            SpriteSize::Full
        } else {
            SpriteSize::Half
        }
    }

    /// How many pixels wide and tall the world view is. A cell holds two, one
    /// over the other.
    pub fn pixels(&self) -> (usize, usize) {
        (self.world.width.into(), usize::from(self.world.height) * 2)
    }

    /// A distance in the rules' pixels, in pixels as drawn.
    pub fn scaled(&self, pixels: f32) -> f32 {
        pixels * f32::from(self.plot) / f32::from(PLOT)
    }

    /// The pixel of the world view that is `within` this many of the rules' pixels
    /// of the top left of `plot`.
    pub fn within(&self, plot: PlotId, (x, y): (usize, usize)) -> (f32, f32) {
        let along = |at: u8, within: usize| {
            let pixels = usize::from(at) * usize::from(PLOT) + within;
            self.scaled(pixels as f32).floor()
        };
        (along(plot.column(), x), along(plot.row(), y))
    }

    /// Where to put a sprite of `size` pixels so its top-left pixel is at `at`
    /// in the world view.
    ///
    /// Plurimus floors a sprite's projected centre to a pixel and steps back
    /// half its size from there, so a whole-number coordinate sits on a
    /// pixel's edge and a rounding error could put it either side. The half
    /// pixel moves it to the pixel's middle.
    pub fn place(&self, at: (f32, f32), size: (usize, usize), z: f32) -> Transform {
        placed(self.world, at, size, z)
    }
}

/// [`Layout::place`] for a camera over the cells of `area`.
pub(in crate::game) fn placed(
    area: Rect,
    at: (f32, f32),
    size: (usize, usize),
    z: f32,
) -> Transform {
    let (width, height) = (f32::from(area.width), f32::from(area.height));
    Transform::from_xyz(
        at.0 + (size.0 / 2) as f32 - width / 2.0 + 0.5,
        height - at.1 - (size.1 / 2) as f32 - 0.5,
        z,
    )
}

/// How many rows a line takes in a large window: two rows of our letters,
/// each 5 pixels and a gap.
pub(in crate::game) const BAND: u16 = 6;

/// The layout for a window of `columns` by `rows`, or `None` when it is
/// smaller than [`MINIMUM`]. A window large enough for plots of 32 pixels
/// between two bands of letters is large. Any other has the largest square
/// plots under that which fit between two lines of text.
// shortcut: rows and columns are the only measure, until a terminal reports
// pixels and density through plurimus.
pub(in crate::game) fn screen_layout(columns: u16, rows: u16) -> Option<Layout> {
    let large = fitted((columns, rows), BAND, u16::MAX).filter(Layout::is_large);
    large.or_else(|| fitted((columns, rows), 1, 2 * PLOT - 1))
}

/// The largest square plots, up to `most`, that fit between two lines `line`
/// rows tall, with everything in the middle of the window.
fn fitted((columns, rows): (u16, u16), line: u16, most: u16) -> Option<Layout> {
    let pixel_rows = rows.saturating_sub(2 * line).saturating_mul(2);
    let plot = (columns / GRID.0).min(pixel_rows / GRID.1).min(most);
    if plot < PLOT {
        return None;
    }
    let (width, height) = (GRID.0 * plot, (GRID.1 * plot).div_ceil(2));
    let x = (columns - width) / 2;
    let y = (rows - height - 2 * line) / 2;
    let world = Rect::new(x, y + line, width, height);
    Some(Layout {
        top: Rect::new(x, y, width, line),
        world,
        bottom: Rect::new(x, world.bottom(), width, line),
        plot,
    })
}

/// The layout for the window as it is now, or `None` while it is too small.
#[derive(Resource, Debug, Default)]
pub(in crate::game) struct Screen(pub Option<Layout>);

/// Lays the screen out again when the window's size changes.
pub(in crate::game) fn resize(size: Res<TerminalSize>, mut screen: ResMut<Screen>) {
    if size.is_changed() {
        screen.0 = screen_layout(size.cols, size.rows);
    }
}

/// Moves the world view to where the layout has it, and stops drawing it
/// while the window is too small.
pub(in crate::game) fn frame_world(
    screen: Res<Screen>,
    mut cameras: Query<(&mut TerminalCamera, &mut Camera), With<WorldCamera>>,
) {
    if !screen.is_changed() {
        return;
    }
    for (mut area, mut camera) in &mut cameras {
        camera.is_active = screen.0.is_some();
        if let Some(layout) = screen.0 {
            *area = TerminalCamera::Fixed(layout.world);
        }
    }
}

/// The layer the colony map is drawn on.
pub(in crate::game) const COLONY: RenderLayers = RenderLayers::layer(0);
/// The layer the auction is drawn on.
pub(in crate::game) const AUCTION: RenderLayers = RenderLayers::layer(1);
/// The layer the inside of the base is drawn on.
pub(in crate::game) const PORT: RenderLayers = RenderLayers::layer(2);

/// The layer the summary between rounds is drawn on.
pub(in crate::game) const SUMMARY: RenderLayers = RenderLayers::layer(3);
/// The layer the title and the choice of a suit and a race are drawn on.
pub(in crate::game) const MENU: RenderLayers = RenderLayers::layer(4);

/// The layer of the overlay, which every screen shows.
pub(in crate::game) const OVERLAY: RenderLayers = RenderLayers::layer(7);

/// Every layer, for what each screen shows.
pub(in crate::game) fn everywhere() -> RenderLayers {
    COLONY.union(&PORT).union(&AUCTION).union(&SUMMARY)
}

/// Turns the world camera to the screen the phase plays on.
pub(in crate::game) fn show(
    play: Res<Play>,
    menu: Res<Menu>,
    look: Res<Look>,
    mut cameras: Query<&mut RenderLayers, With<WorldCamera>>,
) {
    let showing = match &play.view().phase {
        _ if *menu != Menu::Playing => MENU,
        Phase::Standings { .. } | Phase::Over => SUMMARY,
        Phase::Arrival(_) if ship::walking_out(&play).is_some() => SUMMARY,
        Phase::Auction(_) if play.for_sale().is_none() => AUCTION,
        _ if port::is_shown(&play, &look) => PORT,
        _ => COLONY,
    };
    for mut layers in &mut cameras {
        layers.set_if_neq(showing.union(&OVERLAY));
    }
}

/// The camera that draws the world view.
#[derive(Component, Debug)]
pub(in crate::game) struct WorldCamera;

fn spawn(mut commands: Commands) {
    commands.spawn((WorldCamera, hud::sprite_camera(0, COLONY)));
}

pub(in crate::game) fn install(app: &mut App) {
    // One world unit is one halfblock pixel: a column wide, half a row tall.
    app.insert_resource(CellSize { x: 1.0, y: 2.0 });
    app.init_resource::<Screen>();
    app.add_systems(Startup, spawn);
}
