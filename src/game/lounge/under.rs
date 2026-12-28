//! What is written under the room: who has each cushion, and the rows for whoever looks
//! at it.

use bevy_ecs::prelude::{
    Commands, Component, DetectChangesMut, Entity, Local, Query, Res, Single, With,
};
use bevy_transform::components::Transform;
use plurimus::ratatui_core::layout::Rect;
use plurimus::ratatui_core::style::{Color, Style};
use plurimus::ratatui_core::text::Line as TextLine;
use plurimus::sprite::PixelBlock;
use plurimus::widget::UiArea;

use super::{Now, Scene, scene};
use crate::game::art::Art;
use crate::game::canvas::Canvas;
use crate::game::hud::{self, Drawing, NOWHERE, TextCamera};
use crate::game::layout::MENU;
use crate::game::letters;
use crate::game::sprite;
use crate::game::title::in_view;
use crate::sim::SEATS;

/// Something written.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::game) enum Text {
    /// Who has a seat.
    Seat(usize),
    Rows,
}

/// How far down the smallest view it is, in its pixels: in a small window, where a line
/// of text is two of them, and in a large one.
const SEAT_TOP: [f32; 2] = [40.0, 36.0];
const ROWS_TOP: [f32; 2] = [52.0, 49.0];
/// How far apart rows of our letters are, and the first and the last of those that are
/// changed.
const PITCH: usize = 7;
const DEEP: usize = 7 * PITCH + 4;

/// Our letters' inks: a trader's name, what is bright and what is not, and the sky
/// round them, which keeps the stars off them.
const NAME: char = 'n';
const BRIGHT: char = 'b';
const DIM: char = 'd';
const SKY: char = 'k';

/// A line of text and the ink it is in.
type Said = (String, char);

const fn ink(is_marked: bool) -> char {
    if is_marked { BRIGHT } else { DIM }
}

pub(super) fn spawn(mut commands: Commands, camera: Single<Entity, With<TextCamera>>) {
    for text in (0..SEATS).map(Text::Seat).chain([Text::Rows]) {
        let lettered = (PixelBlock::default(), Transform::default(), MENU);
        commands.spawn((text, hud::unwritten(*camera), lettered));
    }
}

/// Writes it while people wait in the room: as terminal text, or in our letters in a
/// large window.
pub(super) fn draw(
    (now, art): (Now, Res<Art>),
    mut drawn: Local<Option<Scene>>,
    mut texts: Query<(&Text, Drawing)>,
) {
    let scene = now.scene();
    // Nothing here moves.
    let scene = scene.map(|scene| Scene { beat: 0, ..scene });
    if *drawn == scene {
        return;
    }
    for (text, (mut written, mut widget, mut area, mut sprite, mut transform)) in &mut texts {
        sprite.rows.clear();
        area.set_if_neq(UiArea::Fixed(NOWHERE));
        let Some(scene) = &scene else { continue };
        let palette = scene.inks(*text, &art);
        let layout = &scene.layout;
        if layout.is_large() {
            let rows = scene.lettered(*text);
            let size = sprite::size(&rows);
            let at = in_view(layout, scene.top(*text));
            let left = at.0 - (size.0 / 2) as f32;
            *transform = layout.place((left, at.1), size, 1.0);
            (sprite.rows, sprite.palette) = (rows, palette);
            continue;
        }
        let ink = |ink| palette.iter().find(|(own, _)| *own == ink);
        let paint = |own| {
            let colour = ink(own).map_or(Color::Reset, |(_, colour)| *colour);
            Style::new().fg(colour).bg(art.menu.space.into())
        };
        let said = scene.said(*text);
        area.set_if_neq(UiArea::Fixed(scene.cells(*text, &said)));
        let lines = said.into_iter();
        let lines = lines.map(|(line, ink)| TextLine::styled(line, paint(ink)));
        written.write(lines.collect(), &mut widget, |text| {
            text.centered().style(paint(DIM))
        });
    }
    *drawn = scene;
}

impl Scene {
    /// The middle of a text's top, in the smallest view's pixels.
    fn top(&self, text: Text) -> (f32, f32) {
        match text {
            Text::Seat(seat) => scene::below(
                &self.layout,
                SEAT_TOP,
                (scene::WIDTH * (seat as f32 + 0.5), 0.0),
            ),
            Text::Rows => scene::below(
                &self.layout,
                ROWS_TOP,
                (scene::WIDTH * SEATS as f32 / 2.0, 0.0),
            ),
        }
    }

    fn said(&self, text: Text) -> Vec<Said> {
        match text {
            Text::Seat(seat) => self.seated(seat),
            Text::Rows => {
                let rows = super::rows(&self.room, self.line).written();
                let said = |(line, is_marked)| (line, ink(is_marked));
                rows.into_iter().map(said).collect()
            }
        }
    }

    /// Who has a seat: their name, with a mark each side of one's own, their cat's race,
    /// and whether they are ready.
    fn seated(&self, seat: usize) -> Vec<Said> {
        let Some(sitter) = self.sitter(seat) else {
            return vec![("BOT".into(), DIM)];
        };
        let name = sitter.called().to_uppercase();
        let is_own = seat == usize::from(self.room.you);
        let mut said = vec![
            (hud::marked(&name, is_own), NAME),
            (sitter.cat.race.name().to_uppercase(), DIM),
        ];
        if sitter.is_ready {
            said.push(("READY".into(), BRIGHT));
        }
        said
    }

    fn inks(&self, text: Text, art: &Art) -> Vec<(char, Color)> {
        let suit = match text {
            Text::Seat(seat) => self.sitter(seat).map(|sitter| sitter.cat.suit),
            Text::Rows => None,
        };
        let suit = suit.map(|suit| (NAME, art.suit(suit).colour.into()));
        let menu = &art.menu;
        let mut inks = vec![
            (BRIGHT, menu.prompt.into()),
            (DIM, menu.dim.into()),
            (SKY, menu.space.into()),
        ];
        inks.extend(suit);
        inks
    }

    /// The cells of a text in a small window.
    fn cells(&self, text: Text, said: &[Said]) -> Rect {
        let (x, y) = in_view(&self.layout, self.top(text));
        let width = said.iter().map(|(line, _)| line.len()).max().unwrap_or(0) as u16;
        let world = self.layout.world;
        Rect::new(
            world.x + (x as u16).saturating_sub(width / 2),
            world.y + y as u16 / 2,
            width,
            said.len() as u16,
        )
    }

    /// The same in our letters, line under line and each in the middle.
    fn lettered(&self, text: Text) -> Vec<String> {
        let lines: Vec<_> = match text {
            Text::Seat(seat) => {
                let said = self.seated(seat).into_iter().enumerate();
                said.map(|(at, (line, ink))| (at * PITCH, letters::rows(&line), ink))
                    .collect()
            }
            Text::Rows => {
                let rows = super::rows(&self.room, self.line).lettered(PITCH, DEEP);
                rows.into_iter()
                    .map(|(down, rows, is_marked)| (down, rows, ink(is_marked)))
                    .collect()
            }
        };
        let widths = lines.iter().map(|(_, rows, _)| rows[0].len());
        let width = widths.max().unwrap_or(0);
        let height = lines.last().map_or(0, |(down, rows, _)| down + rows.len());
        let (plot, size) = (self.layout.plot.into(), self.layout.sprites());
        let mut canvas = Canvas::blank((width, height), plot, size, SKY);
        for (down, rows, ink) in lines {
            canvas.paint(((width - rows[0].len()) / 2, down), &rows, Some(ink));
        }
        canvas.into_rows()
    }
}
