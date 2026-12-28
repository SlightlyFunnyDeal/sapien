//! Sprites at the size the window has room for. Each is drawn once, as rows
//! of letters, and shown halved or as drawn.
//!
//! An uppercase letter is the same colour as its lowercase one and marks a
//! detail, such as an eye, that halving keeps.

/// What a sprite's art leaves see-through.
pub(in crate::game) const CLEAR: char = '.';

/// How large sprites are shown. A plot holds art of 32 pixels a side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::game) enum SpriteSize {
    Half,
    Full,
}

impl SpriteSize {
    /// How many pixels one pixel of a halved sprite takes at this size.
    pub const fn factor(self) -> usize {
        match self {
            Self::Half => 1,
            Self::Full => 2,
        }
    }

    /// The rows of `art` at this size, details in plain letters.
    pub fn rows(self, art: &str) -> Vec<String> {
        shrunk(art, usize::from(self == Self::Half))
    }
}

/// The rows of `art` halved `times` times, details in plain letters.
pub(in crate::game) fn shrunk(art: &str, times: usize) -> Vec<String> {
    let mut pixels: Vec<Vec<char>> = art.lines().map(|line| line.chars().collect()).collect();
    for _ in 0..times {
        pixels = halved(&pixels);
    }
    pixels
        .iter()
        .map(|row| row.iter().map(char::to_ascii_lowercase).collect())
        .collect()
}

/// How many pixels wide and tall drawn rows are.
pub(in crate::game) fn size(rows: &[String]) -> (usize, usize) {
    (rows.first().map_or(0, String::len), rows.len())
}

/// The rows turned to face the other way.
pub(in crate::game) fn mirrored(rows: &[String]) -> Vec<String> {
    rows.iter().map(|row| row.chars().rev().collect()).collect()
}

/// Each 2 by 2 block as one pixel: its first detail, else its commonest
/// letter, the first of equals, and clear with fewer than two painted pixels.
fn halved(pixels: &[Vec<char>]) -> Vec<Vec<char>> {
    let (pairs_of_rows, _) = pixels.as_chunks::<2>();
    pairs_of_rows
        .iter()
        .map(|[upper, lower]| {
            let blocks = upper
                .as_chunks::<2>()
                .0
                .iter()
                .zip(lower.as_chunks::<2>().0);
            blocks
                .map(|([a, b], [c, d])| block_letter([*a, *b, *c, *d]))
                .collect()
        })
        .collect()
}

fn block_letter(block: [char; 4]) -> char {
    if let Some(detail) = block.into_iter().find(char::is_ascii_uppercase) {
        return detail;
    }
    let count = |letter| block.iter().filter(|other| **other == letter).count();
    if count(CLEAR) > 2 {
        return CLEAR;
    }
    // `max_by_key` keeps the last of equals, so look from the end.
    let painted = block.into_iter().rev().filter(|letter| *letter != CLEAR);
    painted.max_by_key(|letter| count(*letter)).unwrap_or(CLEAR)
}
