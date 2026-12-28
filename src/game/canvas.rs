//! Painting a picture the size of the world view, as rows of letters.

use super::layout::{Layout, PLOT};
use super::sprite::{CLEAR, SpriteSize};

/// A picture being painted.
pub(in crate::game) struct Canvas {
    pub pixels: Vec<Vec<char>>,
    /// The side of a plot, in pixels.
    pub plot: usize,
    pub size: SpriteSize,
    /// How many pixels the thinnest line takes.
    pub unit: usize,
}

impl Canvas {
    /// The size of the world view, filled with `ink`.
    pub fn new(layout: &Layout, ink: char) -> Self {
        Self::blank(layout.pixels(), layout.plot.into(), layout.sprites(), ink)
    }

    /// A picture `width` by `height` pixels, for plots `plot` pixels a side and
    /// sprites at `size`, filled with `ink`.
    pub fn blank(
        (width, height): (usize, usize),
        plot: usize,
        size: SpriteSize,
        ink: char,
    ) -> Self {
        Self {
            pixels: vec![vec![ink; width]; height],
            plot,
            size,
            unit: size.factor(),
        }
    }

    /// A distance in the rules' pixels, in the picture's.
    pub fn spread(&self, pixels: usize) -> usize {
        pixels * self.plot / usize::from(PLOT)
    }

    /// Paints a solid box. `at` and `size` must lie inside it.
    pub fn fill(&mut self, at: (usize, usize), size: (usize, usize), ink: char) {
        for row in &mut self.pixels[at.1..][..size.1] {
            row[at.0..][..size.0].fill(ink);
        }
    }

    /// Draws a sprite's solid pixels with its top-left corner at `at`, all in
    /// `ink` or, without one, in the sprite's own letters.
    pub fn stamp(&mut self, at: (usize, usize), art: &str, ink: Option<char>) {
        self.paint(at, &self.size.rows(art), ink);
    }

    /// Draws rows of letters as they are, the same way.
    pub fn paint(&mut self, at: (usize, usize), rows: &[String], ink: Option<char>) {
        for (dy, line) in rows.iter().enumerate() {
            for (dx, letter) in line
                .chars()
                .enumerate()
                .filter(|(_, letter)| *letter != CLEAR)
            {
                self.pixels[at.1 + dy][at.0 + dx] = ink.unwrap_or(letter);
            }
        }
    }

    /// The painted rows.
    pub fn into_rows(self) -> Vec<String> {
        self.pixels.into_iter().map(String::from_iter).collect()
    }
}
