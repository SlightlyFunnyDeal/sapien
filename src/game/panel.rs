//! A box of rows over the title, with a cat asleep on its edge.

use bevy_app::{App, Startup};
use bevy_ecs::prelude::{
    Commands, Component, DetectChangesMut, Entity, Local, Mut, Res, Single, With,
};
use bevy_ecs::schedule::IntoScheduleConfigs;
use bevy_transform::components::Transform;
use plurimus::ratatui_core::layout::Rect;
use plurimus::ratatui_core::style::{Color, Style};
use plurimus::ratatui_core::text::Line;
use plurimus::sprite::PixelBlock;
use plurimus::widget::{UiArea, UiWidget};

use super::art::{Art, CAT_ASLEEP};
use super::canvas::Canvas;
use super::cue::Sound;
use super::hud::{self, Drawing, NOWHERE, OverCamera, Written};
use super::layout::{Layout, OVERLAY, Screen};
use super::letters;
use super::menu::Shown;
use super::online::Online;
use super::overlay::OVERLAY_Z;
use super::pause::Open;
use super::play::Play;
use super::rows::Rows;
use super::settings::Settings;
use super::sprite::{self, CLEAR, SpriteSize};
use super::summary::corner;
use crate::sim::Cat;

/// The box, with the cat on it and what it dreams.
#[derive(Component, Debug)]
pub(in crate::game) struct Panel;

/// What the box is drawn in. A cat's parts have the small letters.
const TITLE: char = 'T';
const BRIGHT: char = 'B';
const DIM: char = 'D';
const INSIDE: char = 'I';

/// What a box is about: its heading and its rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::game) struct Contents {
    pub heading: &'static str,
    pub rows: Rows,
}

/// What the box shows, so it is only drawn again when that changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::game) struct Face {
    layout: Layout,
    contents: Contents,
    /// How far the cat's dream has come. It breathes out for half of it.
    dream: usize,
}

/// Where everything in the box goes at one size of sprites, in its pixels.
struct Plan {
    /// How far the box's edge is from the top of the smallest view.
    top: usize,
    /// The inside of the box.
    size: (usize, usize),
    /// How far down the inside the heading is, and the first row under it.
    heading: usize,
    first: usize,
    /// How far the cat keeps from the box's right end.
    right: usize,
    /// How far left of the cat and above its ears each "Z" is.
    dream: [(usize, usize); 2],
}

const SMALL: Plan = Plan {
    top: 37,
    size: (72, 30),
    heading: 4,
    first: 12,
    right: 3,
    dream: [(8, 0), (15, 5)],
};
const LARGE: Plan = Plan {
    top: 62,
    size: (232, 86),
    heading: 6,
    first: 20,
    right: 6,
    dream: [(9, 0), (17, 6)],
};

/// How far the last row is under the first in a large window, and each under the one
/// before.
const DEEP: usize = 56;
const PITCH: usize = 11;
/// How many cells the rows have in a small window, side by side and one under the other.
const ROOM: (u16, u16) = (63, 8);

/// How many rows of a cat lie over the edge it sleeps on, at half size.
pub(in crate::game) const BODY: usize = 6;

impl Plan {
    const fn of(size: SpriteSize) -> Self {
        match size {
            SpriteSize::Half => SMALL,
            SpriteSize::Full => LARGE,
        }
    }

    /// How much of the picture is over the box: the cat and its dream.
    const fn above(&self, factor: usize) -> usize {
        BODY * factor + self.dream[1].1
    }
}

fn spawn(mut commands: Commands, camera: Single<Entity, With<OverCamera>>) {
    let picture = (PixelBlock::default(), Transform::default(), OVERLAY);
    commands.spawn((Panel, hud::unwritten(*camera), picture));
}

/// Draws the box while one is open. In a small window its rows are terminal text on it,
/// and in a large one they are in our letters.
pub(in crate::game) fn draw(
    (open, shown, settings): (Res<Open>, Res<Shown>, Res<Settings>),
    (play, sound, online): (Res<Play>, Res<Sound>, Res<Online>),
    (art, screen): (Res<Art>, Res<Screen>),
    mut drawn: Local<Option<Face>>,
    panel: Single<Drawing, With<Panel>>,
) {
    let (mut written, mut widget, mut area, mut sprite, mut transform) = panel.into_inner();
    let contents = match *open {
        Open::Settings(marked) => Some(settings.contents(&play, *sound, marked)),
        Open::Online(marked) => Some(online.contents(marked)),
        _ => None,
    };
    let ticks = shown.ticks();
    let now = screen.0.zip(contents).map(|(layout, contents)| Face {
        layout,
        contents,
        dream: (ticks / 12 % 4) as usize,
    });
    if *drawn == now {
        return;
    }
    drawn.clone_from(&now);
    let Some(face) = now else {
        sprite.rows.clear();
        area.set_if_neq(UiArea::Fixed(NOWHERE));
        return;
    };
    let (rows, at) = face.picture();
    *transform = face.layout.place(at, sprite::size(&rows), OVERLAY_Z);
    sprite.rows = rows;
    sprite.palette = palette(&art);
    let cells = if face.layout.is_large() {
        NOWHERE
    } else {
        face.write((&mut written, &mut widget), &art);
        face.cells()
    };
    area.set_if_neq(UiArea::Fixed(cells));
}

fn palette(art: &Art) -> Vec<(char, Color)> {
    let menu = &art.menu;
    let mut palette = art.cat_palette(Cat::default());
    palette.extend([
        (TITLE, menu.title.into()),
        (BRIGHT, menu.prompt.into()),
        (DIM, menu.dim.into()),
        (INSIDE, menu.panel.into()),
    ]);
    palette
}

impl Face {
    /// The box with all that is drawn on it, and where its top left goes in the
    /// world view.
    fn picture(&self) -> (Vec<String>, (f32, f32)) {
        let size = self.layout.sprites();
        let (plan, factor) = (Plan::of(size), size.factor());
        let (width, height) = plan.size;
        let (wide, above) = (width + 2 * factor, plan.above(factor));
        let whole = (wide, above + height + 2 * factor);
        let mut canvas = Canvas::blank(whole, self.layout.plot.into(), size, CLEAR);
        canvas.fill((0, above), (wide, height + 2 * factor), DIM);
        let inside = (factor, above + factor);
        canvas.fill(inside, plan.size, INSIDE);
        let mut line = |down: usize, rows: Vec<String>, ink| {
            let left = inside.0 + width.saturating_sub(rows[0].len()) / 2;
            canvas.paint((left, inside.1 + down), &rows, Some(ink));
        };
        line(plan.heading, letters::rows(self.contents.heading), TITLE);
        if self.layout.is_large() {
            for (down, rows, is_marked) in self.contents.rows.lettered(PITCH, DEEP) {
                let ink = if is_marked { BRIGHT } else { DIM };
                line(plan.first + down, rows, ink);
            }
        }
        self.sleep(&mut canvas, &plan);
        let (left, top) = (
            (self.layout.pixels().0 - wide) / 2,
            corner(&self.layout).1 as usize + plan.top - above,
        );
        (canvas.into_rows(), (left as f32, top as f32))
    }

    /// Lays the cat along the box's edge, and lets its "Z"s come and go.
    fn sleep(&self, canvas: &mut Canvas, plan: &Plan) {
        let cat = canvas.size.rows(CAT_ASLEEP[self.dream / 2]);
        let left = canvas.pixels[0].len() - cat[0].len() - plan.right;
        let ears = plan.dream[1].1;
        canvas.paint((left, ears), &cat, None);
        let near = (matches!(self.dream, 1 | 2), plan.dream[0], BRIGHT);
        let far = (self.dream >= 2, plan.dream[1], DIM);
        for (is_there, (before, over), ink) in [near, far] {
            if is_there {
                canvas.paint((left - before, ears - over), &letters::rows("Z"), Some(ink));
            }
        }
    }

    /// The cells the terminal's text takes in a small window, from the first row to the
    /// last.
    fn cells(&self) -> Rect {
        let world = self.layout.world;
        let down = corner(&self.layout).1 as usize + SMALL.top + 1 + SMALL.first;
        let (width, height) = ROOM;
        Rect::new(
            world.x + (world.width - width) / 2,
            world.y + (down / 2) as u16,
            width,
            height,
        )
    }

    fn write(&self, (written, widget): (&mut Written, &mut Mut<UiWidget>), art: &Art) {
        let paint = |colour| Style::new().fg(colour).bg(art.menu.panel.into());
        let (dim, bright) = (paint(art.menu.dim.into()), paint(art.menu.prompt.into()));
        let lines = self.contents.rows.written().into_iter();
        let lines =
            lines.map(|(text, is_marked)| Line::styled(text, if is_marked { bright } else { dim }));
        written.write(lines.collect(), widget, |text| text.centered().style(dim));
    }
}

pub(in crate::game) fn install(app: &mut App) {
    app.add_systems(Startup, spawn.after(hud::spawn));
}
