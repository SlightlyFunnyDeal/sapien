//! What a scene is put together from: the room behind it, and its words, which a large
//! window has in our letters and a small one in the terminal's.

use plurimus::ratatui_core::buffer::Buffer;
use plurimus::ratatui_core::layout::Rect;
use plurimus::ratatui_core::style::{Color, Style};
use plurimus::ratatui_core::widgets::Widget;

use crate::game::art::RoomColours;
use crate::game::letters::Alphabet;
use crate::game::sketch::Sketch;
use crate::game::sprite::SpriteSize;
use crate::sim::VIEW_WIDTH;

/// How far apart the seams of a wall are.
const PANEL: usize = 24;

/// How words are written, and the one colour of what is behind them.
#[derive(Debug, Clone, Copy)]
pub(super) struct Pen {
    pub alphabet: Alphabet,
    pub ink: Color,
    pub ground: Color,
}

impl Pen {
    pub fn new(alphabet: Alphabet, ink: impl Into<Color>, ground: impl Into<Color>) -> Self {
        Self {
            alphabet,
            ink: ink.into(),
            ground: ground.into(),
        }
    }
}

/// Words in a picture, and the cell of the world view they start in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Sign {
    pub at: (usize, usize),
    pub text: String,
    pub style: Style,
}

/// All the words of a picture in a small window. It leaves every other cell alone.
#[derive(Debug)]
pub(super) struct Signs(pub Vec<Sign>);

impl Widget for &Signs {
    fn render(self, area: Rect, buffer: &mut Buffer) {
        for Sign { at, text, style } in &self.0 {
            let (x, y) = (area.x + at.0 as u16, area.y + at.1 as u16);
            buffer.set_string(x, y, text, *style);
        }
    }
}

/// A picture being drawn. Places are those of a [`Sketch`], and rows with words in them
/// are even.
pub(super) struct Stage<'a> {
    pub sketch: Sketch<'a>,
    /// How large the picture is, in pixels as drawn.
    pub view: (usize, usize),
    pub signs: Vec<Sign>,
}

impl Stage<'_> {
    /// How many pixels as drawn `text` takes.
    fn wide(&self, text: &str, alphabet: Alphabet) -> usize {
        match self.sketch.size {
            SpriteSize::Full => alphabet.width(text),
            SpriteSize::Half => text.len(),
        }
    }

    /// Writes at a pixel as drawn, which is the upper one of its cell.
    fn write(&mut self, at: (usize, usize), text: &str, pen: Pen) {
        let end = at.0 + self.wide(text, pen.alphabet);
        debug_assert!(end <= self.view.0, "the picture cuts {text:?} off");
        match self.sketch.size {
            SpriteSize::Full => {
                self.sketch.paint.write(at, pen.alphabet, text, pen.ink);
            }
            SpriteSize::Half => self.signs.push(Sign {
                at: (at.0, at.1 / 2),
                text: text.into(),
                style: Style::new().fg(pen.ink).bg(pen.ground),
            }),
        }
    }

    pub fn say(&mut self, at: (usize, usize), text: &str, pen: Pen) {
        self.write(self.sketch.at(at), text, pen);
    }

    /// The same with its middle at a place.
    pub fn say_amid(&mut self, at: (usize, usize), text: &str, pen: Pen) {
        let (middle, top) = self.sketch.at(at);
        let left = middle.saturating_sub(self.wide(text, pen.alphabet) / 2);
        self.write((left, top), text, pen);
    }

    /// A bubble whose tail ends over a place, as far to a side as the screen has room.
    pub fn bubble(&mut self, over: (usize, usize), text: &str) {
        let menu = &self.sketch.art.menu;
        let pen = Pen::new(Alphabet::Heavy, menu.space, menu.prompt);
        let (pad, gap) = match self.sketch.size {
            SpriteSize::Full => ((4, 3), 11),
            SpriteSize::Half => ((1, 0), 2),
        };
        let factor = self.sketch.size.factor();
        let (tail, end) = self.sketch.at(over);
        let wide = self.wide(text, pen.alphabet) + 2 * pad.0;
        let first = self.sketch.corner.0;
        let last = first + VIEW_WIDTH as usize * factor - wide;
        let left = tail.saturating_sub(wide / 2).clamp(first, last);
        let (foot, top) = (end - 2 * factor, end - 2 * factor - gap);
        let paint = &mut *self.sketch.paint;
        paint.fill((left, top), (wide, gap), pen.ground);
        paint.fill((tail, foot), (2 * factor, factor), pen.ground);
        paint.fill((tail, foot + factor), (factor, factor), pen.ground);
        self.write((left + pad.0, top + pad.1), text, pen);
    }

    /// A rubber stamp with its middle at a place: an outline on `paper`, or a solid one
    /// where the terminal's letters would not fit an outline.
    pub fn stamped(&mut self, at: (usize, usize), text: &str, ink: Color, paper: Color) {
        let (middle, top) = self.sketch.at(at);
        let wide = self.wide(text, Alphabet::Heavy);
        let left = middle.saturating_sub(wide / 2);
        let paint = &mut *self.sketch.paint;
        if self.sketch.size == SpriteSize::Full {
            paint.fill((left - 4, top), (wide + 8, 13), ink);
            paint.fill((left - 3, top + 1), (wide + 6, 11), paper);
            self.write((left, top + 4), text, Pen::new(Alphabet::Heavy, ink, paper));
        } else {
            paint.fill((left - 1, top), (wide + 2, 6), ink);
            self.write((left, top + 2), text, Pen::new(Alphabet::Heavy, paper, ink));
        }
    }

    /// Fills the whole window with one colour.
    pub fn flood(&mut self, colour: Color) {
        self.sketch.paint.fill((0, 0), self.view, colour);
    }

    /// A room whose floor starts at a row and goes on to the lower edge of the window.
    pub fn room(&mut self, colours: &RoomColours, floor: usize) {
        let factor = self.sketch.size.factor();
        let (_, foot) = self.sketch.at((0, floor));
        self.flood(colours.wall.into());
        let paint = &mut *self.sketch.paint;
        let first = self.sketch.corner.0 % (PANEL * factor);
        for left in (first..self.view.0).step_by(PANEL * factor) {
            paint.fill((left, 0), (factor, foot), colours.seam.into());
        }
        paint.fill((0, foot), self.view, colours.floor.into());
        paint.fill((0, foot), (self.view.0, factor), colours.edge.into());
    }
}
