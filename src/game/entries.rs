//! The title's menu: its rows under the parade, with the marked one bright.

use bevy_app::{App, Startup};
use bevy_ecs::prelude::{Commands, Component, DetectChangesMut, Entity, Local, Res, Single, With};
use bevy_ecs::schedule::IntoScheduleConfigs;
use bevy_transform::components::Transform;
use plurimus::ratatui_core::layout::Rect;
use plurimus::ratatui_core::style::Style;
use plurimus::ratatui_core::text::Line;
use plurimus::sprite::PixelBlock;
use plurimus::widget::UiArea;

use super::art::Art;
use super::hud::{self, Drawing, NOWHERE, TextCamera};
use super::layout::{Layout, MENU, Screen};
use super::letters;
use super::menu::{Entry, Menu, Shown, entries};
use super::online::Online;
use super::pause::Open;
use super::save::Waiting;
use super::sprite::{self, CLEAR};
use super::title;

/// The menu's rows on screen.
#[derive(Component, Debug)]
pub(in crate::game) struct Entries;

/// What the letters are drawn in: the marked row, the others, and the sky round
/// them, which keeps the stars off them.
const BRIGHT: char = 'b';
const DIM: char = 'd';
const SKY: char = 'k';

/// In front of the stars and the parade.
const ENTRIES_Z: f32 = 6.0;

fn spawn(mut commands: Commands, camera: Single<Entity, With<TextCamera>>) {
    let lettered = (PixelBlock::default(), Transform::default(), MENU);
    commands.spawn((Entries, hud::unwritten(*camera), lettered));
}

/// Shows the menu once the name has filled in, while nothing lies over it: as
/// terminal text, or in our letters in a large window.
pub(in crate::game) fn draw(
    (menu, shown, open): (Res<Menu>, Res<Shown>, Res<Open>),
    (waiting, online): (Res<Waiting>, Res<Online>),
    (art, screen): (Res<Art>, Res<Screen>),
    mut drawn: Local<Option<(Layout, Entry)>>,
    drawing: Single<Drawing, With<Entries>>,
) {
    let (mut written, mut widget, mut area, mut sprite, mut transform) = drawing.into_inner();
    let marked = match *menu {
        Menu::Title(entry) if shown.is_filled() && !open.is_open() => Some(entry),
        _ => None,
    };
    let now = screen.0.zip(marked);
    if *drawn == now {
        return;
    }
    *drawn = now;
    sprite.rows.clear();
    let Some((layout, marked)) = now else {
        area.set_if_neq(UiArea::Fixed(NOWHERE));
        return;
    };
    let entries = entries(waiting.is_there(), online.is_there());
    if layout.is_large() {
        area.set_if_neq(UiArea::Fixed(NOWHERE));
        let rows = lettered(&entries, marked, under_parade(&layout).1);
        let size = sprite::size(&rows);
        *transform = layout.place(middle(&layout, size), size, ENTRIES_Z);
        sprite.rows = rows;
        sprite.palette = vec![
            (BRIGHT, art.menu.prompt.into()),
            (DIM, art.menu.dim.into()),
            (SKY, art.menu.space.into()),
        ];
        return;
    }
    let paint = |colour| Style::new().fg(colour).bg(art.menu.space.into());
    let (dim, bright) = (paint(art.menu.dim.into()), paint(art.menu.prompt.into()));
    let said = said(&entries, marked);
    let width = widest(&entries, str::len);
    let (left, top) = middle(&layout, (width, 2 * said.len()));
    let (left, top) = (
        layout.world.x + left as u16,
        layout.world.y + top as u16 / 2,
    );
    let cells = Rect::new(left, top, width as u16, said.len() as u16);
    area.set_if_neq(UiArea::Fixed(cells));
    let lines = said
        .into_iter()
        .map(|(text, is_marked)| Line::styled(text, if is_marked { bright } else { dim }));
    written.write(lines.collect(), &mut widget, |text| {
        text.centered().style(dim)
    });
}

/// Where something of `size` pixels goes in the world view to be in the middle
/// of what is under the parade.
fn middle(layout: &Layout, size: (usize, usize)) -> (f32, f32) {
    let (under, room) = under_parade(layout);
    let left = layout.pixels().0.saturating_sub(size.0) / 2;
    let top = under + room.saturating_sub(size.1) / 2;
    (left as f32, top as f32)
}

/// Where in the world view the parade ends, and how much is left under it, in pixels.
fn under_parade(layout: &Layout) -> (usize, usize) {
    let under = 2 * usize::from(title::under_parade(layout) - layout.world.y);
    (under, layout.pixels().1.saturating_sub(under))
}

/// Each of `rows`, and whether it is the marked one, which has a mark each side.
fn said(rows: &[Entry], marked: Entry) -> Vec<(String, bool)> {
    let row = |entry: &Entry| {
        let is_marked = *entry == marked;
        (hud::marked(entry.name(), is_marked), is_marked)
    };
    rows.iter().map(row).collect()
}

/// How wide the longest of `rows` is when marked, as `width` measures it. All of them
/// get that room, so none moves when another is marked.
fn widest(rows: &[Entry], width: fn(&str) -> usize) -> usize {
    let marked = rows.iter().map(|entry| hud::marked(entry.name(), true));
    marked.map(|text| width(&text)).max().unwrap_or(0)
}

/// The rows in our letters, two pixels apart if that fits in `room` and otherwise one.
fn lettered(entries: &[Entry], marked: Entry, room: usize) -> Vec<String> {
    let width = widest(entries, letters::width);
    let fits = entries.len() * (letters::HEIGHT + 2) - 2 <= room;
    let gap = if fits { 2 } else { 1 };
    let mut rows = Vec::new();
    for (text, is_marked) in said(entries, marked) {
        let ink = if is_marked { BRIGHT } else { DIM };
        let line = letters::inked(letters::rows(&text), ink);
        rows.extend(letters::centred(line, width));
        rows.extend(vec![CLEAR.to_string().repeat(width); gap]);
    }
    rows.truncate(rows.len() - gap);
    let sky = |row: String| row.replace(CLEAR, &SKY.to_string());
    rows.into_iter().map(sky).collect()
}

pub(in crate::game) fn install(app: &mut App) {
    app.add_systems(Startup, spawn.after(hud::spawn));
}
