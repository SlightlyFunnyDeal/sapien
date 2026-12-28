//! The manual: a book over whatever is on screen, on `?`. Two facing pages are
//! about one thing, a picture on the left and the words on the right.
//!
//! `contents` says what it is open at and lists the topics. `pages`, `modes`, `races`
//! and `worlds` have the words, and `pictures` what is beside them.

#[cfg(test)]
mod tests;

mod contents;
mod modes;
mod pages;
mod pictures;
mod races;
mod worlds;

pub(in crate::game) use contents::Page;
pub(in crate::game) use modes::mode;
pub(in crate::game) use pages::Topic;
pub(in crate::game) use races::race;
pub(in crate::game) use worlds::world;

use bevy_app::{App, Startup};
use bevy_ecs::prelude::{
    Commands, Component, DetectChangesMut, Entity, Local, Query, Res, Single, With,
};
use bevy_ecs::schedule::IntoScheduleConfigs;
use bevy_transform::components::Transform;
use plurimus::bevy_camera::Camera;
use plurimus::bevy_camera::visibility::RenderLayers;
use plurimus::ratatui_core::layout::Rect;
use plurimus::ratatui_core::style::{Color, Style};
use plurimus::ratatui_core::text::Line;
use plurimus::render::TerminalCamera;
use plurimus::sprite::PixelBlock;
use plurimus::widget::{UiArea, UiWidget};

use super::art::{Art, CAT_WALK};
use super::hud::{self, NOWHERE, OverCamera, Written};
use super::layout::{Layout, Screen, placed};
use super::letters::{self, Alphabet, HEIGHT, INK};
use super::menu::Menu;
use super::paint::Paint;
use super::pause::Open;
use super::play::Play;
use super::settings::Settings;
use super::sketch::{PICTURE, Sketch};
use super::sprite::{self, SpriteSize};
use super::title::NAME;
use crate::sim::{Cat, Rules, VIEW_HEIGHT, VIEW_WIDTH, World, WorldId};

/// The layer only the book's camera shows.
const BOOK: RenderLayers = RenderLayers::layer(8);

/// How wide the cover shows round the pages, and the fold between them.
const COVER: usize = 2;
const FOLD: usize = 6;
/// Between two rows of print, and what a new paragraph adds.
const LEADING: usize = 2;
const PARAGRAPH: usize = 3;
/// How far under the top of a page its picture starts, in pixels of a halved
/// sprite.
const HEADED: usize = 7;

/// The camera that draws the book, over the screen and its text.
#[derive(Component, Debug)]
pub(in crate::game) struct BookCamera;

/// The book as drawn.
#[derive(Component, Debug)]
pub(in crate::game) struct Book;

/// One of two facing pages, and in a small window the terminal text on it.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::game) enum Leaf {
    Left,
    Right,
}

/// Where things are in the book, in its pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Pages {
    /// The cells it covers.
    area: Rect,
    /// How many of the window's pixels one of the book's takes, more than one
    /// only in a very large window.
    times: usize,
    /// The whole book.
    size: (usize, usize),
    /// How far what is printed keeps from the edge and the fold.
    margin: usize,
    sprites: SpriteSize,
}

impl Pages {
    fn new(layout: &Layout) -> Self {
        let (pad, rows, margin) = match layout.sprites() {
            SpriteSize::Full => (8, 4, 10),
            SpriteSize::Half => (4, 2, 6),
        };
        let world = layout.world;
        let area = Rect::new(
            world.x + pad,
            world.y + rows,
            world.width - 2 * pad,
            world.height - 2 * rows,
        );
        let (wide, tall) = (usize::from(area.width), usize::from(area.height) * 2);
        let factor = layout.sprites().factor();
        // How large the book is in the smallest window with sprites of this size.
        let least = (
            VIEW_WIDTH as usize * factor - 2 * usize::from(pad),
            VIEW_HEIGHT as usize * factor - 4 * usize::from(rows),
        );
        let times = (wide / least.0).min(tall / least.1).max(1);
        Self {
            area,
            times,
            size: (wide.div_ceil(times), tall.div_ceil(times)),
            margin,
            sprites: layout.sprites(),
        }
    }

    /// Whether its text is print, and not the terminal's own.
    fn is_printed(self) -> bool {
        self.sprites == SpriteSize::Full
    }

    /// What its headings are in. The heavy letters are too wide for a small page.
    fn alphabet(self) -> Alphabet {
        if self.is_printed() {
            Alphabet::Heavy
        } else {
            Alphabet::Print
        }
    }

    /// How wide the print on a page may be.
    const fn width(self) -> usize {
        self.size.0 / 2 - 2 * self.margin
    }

    /// Where the print on a page starts.
    const fn left(self, leaf: Leaf) -> usize {
        match leaf {
            Leaf::Left => self.margin,
            Leaf::Right => self.size.0 / 2 + self.margin,
        }
    }

    /// How far down the page numbers are.
    const fn foot(self) -> usize {
        self.size.1 - self.margin - HEIGHT + 2
    }

    /// The cells of a page's text in a small window.
    fn cells(self, leaf: Leaf) -> Rect {
        let top = self.margin.div_ceil(2) as u16;
        let bottom = (self.foot() / 2) as u16;
        let rows = bottom.saturating_sub(top);
        let (x, y) = (self.area.x + self.left(leaf) as u16, self.area.y + top);
        Rect::new(x, y, self.width() as u16, rows)
    }
}

fn spawn(mut commands: Commands, camera: Single<Entity, With<OverCamera>>) {
    commands.spawn((BookCamera, hud::sprite_camera(3, BOOK)));
    commands.spawn((Book, PixelBlock::default(), Transform::default(), BOOK));
    for leaf in Leaf::ALL {
        commands.spawn((leaf, hud::unwritten(*camera)));
    }
}

/// Draws the book again when it opens, a page turns or the window changes, and
/// puts it away when it closes.
pub(in crate::game) fn draw(
    (open, screen, art): (Res<Open>, Res<Screen>, Res<Art>),
    (play, menu, settings): (Res<Play>, Res<Menu>, Res<Settings>),
    mut drawn: Local<Option<(Layout, Page)>>,
    (camera, book): (
        Single<(&mut Camera, &mut TerminalCamera), With<BookCamera>>,
        Single<(&mut PixelBlock, &mut Transform), With<Book>>,
    ),
    mut leaves: Query<(&Leaf, &mut Written, &mut UiWidget, &mut UiArea)>,
) {
    let page = match *open {
        Open::Manual { page, .. } => Some(page),
        _ => None,
    };
    let now = screen.0.zip(page);
    if *drawn == now {
        return;
    }
    *drawn = now;
    let ((mut camera, mut area), (mut sprite, mut transform)) =
        (camera.into_inner(), book.into_inner());
    camera.is_active = now.is_some();
    let Some((layout, page)) = now else {
        sprite.rows.clear();
        for (.., mut cells) in &mut leaves {
            cells.set_if_neq(UiArea::Fixed(NOWHERE));
        }
        return;
    };
    let (rules, world) = if *menu == Menu::Playing {
        (play.rules().clone(), play.view().colony.world)
    } else {
        let rules = settings.opening().rules(play.given());
        (rules.on(&World::of(settings.world)), settings.world)
    };
    let pages = Pages::new(&layout);
    *area = TerminalCamera::Fixed(pages.area);
    let rows;
    (rows, sprite.palette) = bound(&pages, page, (&rules, play.given(), world), &art);
    sprite.rows = fitted(&rows, &pages);
    *transform = placed(pages.area, (0.0, 0.0), sprite::size(&sprite.rows), 0.0);
    let style = Style::new()
        .fg(art.book.ink.into())
        .bg(art.book.paper.into());
    for (leaf, mut written, mut widget, mut cells) in &mut leaves {
        let lines = leaf.lines(&pages, page, (&rules, play.given()), &art);
        let there = if lines.is_empty() {
            NOWHERE
        } else {
            pages.cells(*leaf)
        };
        cells.set_if_neq(UiArea::Fixed(there));
        written.write(lines, &mut widget, |text| text.style(style));
    }
}

impl Leaf {
    const ALL: [Self; 2] = [Self::Left, Self::Right];

    /// The terminal text on it: half of the contents or what is said of a topic, and
    /// nothing where the book is printed.
    fn lines(
        self,
        pages: &Pages,
        page: Page,
        of: (&Rules, &Rules),
        art: &Art,
    ) -> Vec<Line<'static>> {
        match (page, self) {
            _ if pages.is_printed() => Vec::new(),
            (Page::Contents(marked), _) => contents::typed(self, marked, pages.width(), art),
            (Page::About(topic), Self::Right) => typed(topic, of, pages.width()),
            (Page::About(_), Self::Left) | (Page::Cover, _) => Vec::new(),
        }
    }
}

/// The rows as large as the window has room for, cut to the cells they cover.
fn fitted(rows: &[String], pages: &Pages) -> Vec<String> {
    let (wide, tall) = (pages.area.width.into(), usize::from(pages.area.height) * 2);
    let mut rows = letters::enlarged(rows, pages.times);
    rows.truncate(tall);
    for row in &mut rows {
        row.truncate(wide);
    }
    rows
}

/// A page's text in lines of at most `width` characters, with an empty one
/// between paragraphs.
fn typed(topic: Topic, of: (&Rules, &Rules), width: usize) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    for paragraph in topic.text(of) {
        if !lines.is_empty() {
            lines.push(Line::default());
        }
        let broken = letters::broken(&paragraph, |line| line.chars().count() <= width);
        lines.extend(broken.into_iter().map(Line::from));
    }
    lines
}

/// What the book is open at as rows of letters, and their colours.
fn bound(
    pages: &Pages,
    page: Page,
    of: (&Rules, &Rules, WorldId),
    art: &Art,
) -> (Vec<String>, Vec<(char, Color)>) {
    let mut paint = Paint::new(pages.size, art.book.cover.into());
    match page {
        Page::Cover => cover(&mut paint, pages, art),
        Page::Contents(marked) => {
            blank(&mut paint, pages, contents::NUMBER, art);
            if pages.is_printed() {
                contents::print(&mut paint, pages, marked, art);
            }
        }
        Page::About(topic) => {
            blank(&mut paint, pages, topic.number(), art);
            about(&mut paint, pages, topic, of, art);
        }
    }
    paint.into_sprite()
}

/// Two facing pages with nothing on them but their numbers, this one and the next.
fn blank(paint: &mut Paint, pages: &Pages, number: usize, art: &Art) {
    let book = &art.book;
    let (width, height) = pages.size;
    let inside = (width - 2 * COVER, height - 2 * COVER);
    paint.fill((COVER, COVER), inside, book.edge.into());
    paint.fill(
        (COVER + 1, COVER),
        (inside.0 - 2, inside.1 - 1),
        book.paper.into(),
    );
    let fold = (width - FOLD) / 2;
    paint.fill((fold, COVER), (FOLD, inside.1 - 1), book.edge.into());
    paint.fill(
        (fold + FOLD / 3, COVER),
        (FOLD / 3, inside.1 - 1),
        book.fold.into(),
    );
    numbered(paint, pages, number, book.faint.into());
}

/// A topic's heading, picture and text.
fn about(
    paint: &mut Paint,
    pages: &Pages,
    topic: Topic,
    (rules, given, world): (&Rules, &Rules, WorldId),
    art: &Art,
) {
    let book = &art.book;
    let (left, top) = (pages.margin, pages.margin);
    let ink = book.heading.into();
    paint.write((left, top), pages.alphabet(), topic.heading(), ink);
    if pages.is_printed() {
        paint.fill((left, top + HEIGHT + 3), (pages.width(), 1), ink);
        printed(paint, pages, &topic.text((rules, given)), book.ink.into());
    }
    let factor = pages.sprites.factor();
    let spare = pages.width().saturating_sub(PICTURE.0 * factor) / 2;
    Sketch {
        art,
        world,
        size: pages.sprites,
        paint,
        corner: (left + spare, top + HEADED * factor),
    }
    .draw(topic, (rules, given));
}

/// Puts this number at the foot of the left page, and the next on the right one.
fn numbered(paint: &mut Paint, pages: &Pages, number: usize, ink: Color) {
    let thin = Alphabet::Print;
    let [left, right] = [number, number + 1].map(|it| it.to_string());
    let end = pages.left(Leaf::Right) + pages.width() - thin.width(&right);
    paint.write((pages.margin, pages.foot()), thin, &left, ink);
    paint.write((end, pages.foot()), thin, &right, ink);
}

/// Prints paragraphs on the right page, and returns how far down they end.
fn printed(paint: &mut Paint, pages: &Pages, text: &[String], ink: Color) -> usize {
    let mut top = pages.margin;
    for paragraph in text {
        for line in Alphabet::Print.wrapped(paragraph, pages.width()) {
            paint.write((pages.left(Leaf::Right), top), Alphabet::Print, &line, ink);
            top += HEIGHT + LEADING;
        }
        top += PARAGRAPH;
    }
    top - PARAGRAPH - LEADING
}

/// The front of the book: its name, a cat, and whom it is not for.
fn cover(paint: &mut Paint, pages: &Pages, art: &Art) {
    let (width, height) = pages.size;
    let gilt: Color = art.book.gilt.into();
    let inset = 2 * COVER;
    paint.fill(
        (inset, inset),
        (width - 2 * inset, height - 2 * inset),
        gilt,
    );
    let inside = (width - 2 * inset - 2, height - 2 * inset - 2);
    paint.fill((inset + 1, inset + 1), inside, art.book.cover.into());
    let factor = pages.sprites.factor();
    let mut write = |text: &str, down: usize, times: usize| {
        let rows = letters::enlarged(&letters::rows(text), times);
        let left = width.saturating_sub(rows[0].len()) / 2;
        paint.stamp((left, down), &rows, &[(INK, gilt)]);
    };
    write(NAME, 9 * factor, factor);
    write("The manual", 18 * factor, 1);
    write("Not for humans", height - inset - 4 * factor - HEIGHT, 1);
    let cat = pages.sprites.rows(CAT_WALK[0]);
    let cat = letters::enlarged(&cat, 2);
    let (wide, tall) = sprite::size(&cat);
    let down = (height + 12 * factor).saturating_sub(tall) / 2;
    let palette = art.cat_palette(Cat::default());
    paint.stamp(((width - wide) / 2, down), &cat, &palette);
}

/// The bottom line while the book is open at a page. No line in play names a key, but
/// these are the manual's.
pub(in crate::game) const fn footer(page: Page) -> &'static str {
    match page {
        Page::Contents(_) => "Up and Down go through the list. Esc closes. Space opens a page.",
        Page::Cover | Page::About(_) => {
            "Left and Right turn the page. Esc closes. Space shows the contents."
        }
    }
}

pub(in crate::game) fn install(app: &mut App) {
    app.add_systems(Startup, spawn.after(hud::spawn));
}
