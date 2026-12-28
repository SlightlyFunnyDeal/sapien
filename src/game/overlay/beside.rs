//! The box with a face at its left and what is said right of it. It is as large
//! whatever it says.

use plurimus::ratatui_core::layout::Rect;
use plurimus::ratatui_core::text::Line;

use super::{EDGE, INSIDE, Said, in_letters, line};
use crate::game::canvas::Canvas;
use crate::game::layout::{Layout, PLOT};
use crate::game::letters;
use crate::game::portrait::SIDE;

/// Where the text begins, in the face's pixels, and how wide it is: in terminal
/// text, and in our letters.
const LEFT: usize = SIDE + 4;
const COLUMNS: usize = 46;
const LETTERS: usize = 128;

/// The box as a picture. A large window has what is said in it in our letters,
/// half way up.
pub(in crate::game) fn rows(said: &[Said], layout: &Layout) -> Vec<String> {
    let size = layout.sprites();
    let unit = size.factor();
    let text = if layout.is_large() {
        LETTERS + 8
    } else {
        COLUMNS + 2
    };
    let (width, height) = (LEFT * unit + text, SIDE * unit);
    let mut canvas = Canvas::blank((width, height), PLOT.into(), size, EDGE);
    canvas.fill((unit, unit), (width - 2 * unit, height - 2 * unit), INSIDE);
    if layout.is_large() {
        let mut rows = Vec::new();
        for said in said {
            if !rows.is_empty() {
                rows.extend(vec![String::new(); letters::HEIGHT]);
            }
            for line in in_letters(said, LETTERS) {
                rows.extend(line);
                rows.push(String::new());
            }
        }
        let top = height.saturating_sub(rows.len()) / 2;
        canvas.paint((LEFT * unit, top), &rows, None);
    }
    canvas.into_rows()
}

/// What is said as terminal text, with an empty line between one thing and the
/// next.
pub(in crate::game) fn lines(said: &[Said]) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    for said in said {
        if !lines.is_empty() {
            lines.push(Line::default());
        }
        let broken = letters::broken(&said.text, |line| line.len() <= COLUMNS);
        lines.extend(broken.into_iter().map(|text| line(text, said.is_bright)));
    }
    lines
}

/// The cells of that many lines in a box that starts `left` pixels into `world`,
/// half way up.
pub(super) fn cells(lines: usize, left: f32, world: Rect) -> Rect {
    let height = (lines as u16).min(world.height);
    Rect::new(
        world.x + left as u16 + LEFT as u16,
        world.y + (world.height - height) / 2,
        COLUMNS as u16,
        height,
    )
}
