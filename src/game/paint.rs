//! Painting many sprites, each in its own colours, into one.

use plurimus::ratatui_core::style::Color;

use super::letters::{Alphabet, INK};
use super::sprite::CLEAR;

/// A picture being painted, one letter a pixel, and the colour of each letter.
#[derive(Debug)]
pub(in crate::game) struct Paint {
    pixels: Vec<Vec<char>>,
    palette: Vec<(char, Color)>,
}

impl Paint {
    /// A picture `width` by `height` pixels, all in one colour.
    pub fn new((width, height): (usize, usize), colour: Color) -> Self {
        let mut paint = Self {
            pixels: Vec::new(),
            palette: Vec::new(),
        };
        let ink = paint.ink(colour);
        paint.pixels = vec![vec![ink; width]; height];
        paint
    }

    /// The letter for `colour`: a printing character of its own.
    fn ink(&mut self, colour: Color) -> char {
        if let Some((ink, _)) = self.palette.iter().find(|(_, other)| *other == colour) {
            return *ink;
        }
        let mut unused = ('!'..='~').filter(|ink| *ink != CLEAR);
        let ink = unused.nth(self.palette.len());
        let ink = ink.expect("a picture has fewer colours than there are characters");
        self.palette.push((ink, colour));
        ink
    }

    /// Paints a solid box, as far as it lies inside the picture.
    pub fn fill(&mut self, at: (usize, usize), size: (usize, usize), colour: Color) {
        let ink = self.ink(colour);
        for row in self.pixels.iter_mut().skip(at.1).take(size.1) {
            for pixel in row.iter_mut().skip(at.0).take(size.0) {
                *pixel = ink;
            }
        }
    }

    /// Draws rows of letters in the colours `palette` has for them, as far as
    /// they lie inside the picture. A letter without one is clear.
    pub fn stamp(&mut self, at: (usize, usize), rows: &[String], palette: &[(char, Color)]) {
        let inks: Vec<_> = palette
            .iter()
            .map(|(letter, colour)| (*letter, self.ink(*colour)))
            .collect();
        let lines = self.pixels.iter_mut().skip(at.1).zip(rows);
        for (line, row) in lines {
            for (pixel, letter) in line.iter_mut().skip(at.0).zip(row.chars()) {
                if let Some((_, ink)) = inks.iter().find(|(own, _)| *own == letter) {
                    *pixel = *ink;
                }
            }
        }
    }

    /// Writes a line of text from its top left.
    pub fn write(&mut self, at: (usize, usize), alphabet: Alphabet, text: &str, colour: Color) {
        self.stamp(at, &alphabet.rows(text), &[(INK, colour)]);
    }

    /// The painted rows, and the colours of their letters.
    pub fn into_sprite(self) -> (Vec<String>, Vec<(char, Color)>) {
        let rows = self.pixels.into_iter().map(String::from_iter).collect();
        (rows, self.palette)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sprites_keep_their_own_colours_and_are_cut_at_the_edge() {
        let mut paint = Paint::new((3, 2), Color::Black);
        let rows = ["ab.a".to_owned(), "a".into(), "a".into()];
        paint.stamp((1, 0), &rows, &[('a', Color::Red), ('b', Color::Black)]);
        paint.stamp((0, 1), &rows, &[('a', Color::Blue)]);
        paint.fill((2, 1), (9, 9), Color::Red);
        let (rows, palette) = paint.into_sprite();
        let colour = |x: usize, y: usize| {
            let ink = rows[y].chars().nth(x).unwrap();
            palette.iter().find(|(own, _)| *own == ink).unwrap().1
        };
        assert_eq!(rows.iter().map(String::len).collect::<Vec<_>>(), [3, 3]);
        assert_eq!(
            [colour(0, 0), colour(1, 0), colour(2, 0)],
            [Color::Black, Color::Red, Color::Black]
        );
        assert_eq!(
            [colour(0, 1), colour(1, 1), colour(2, 1)],
            [Color::Blue, Color::Red, Color::Red]
        );
        assert_eq!(palette.len(), 3, "a colour has one letter");
    }
}
