//! How large a page draws the game, once and for all as it opens.

use crate::game::{LARGE, MINIMUM};

/// The smallest a pixel of the large grid may be, in the page's pixels, for its
/// letters to be read.
const LEAST: f64 = 4.0;

/// The size of the page's font, in the page's pixels, for a window that is so many of
/// them across and down, on a display with `ratio` pixels of its own to each. The window
/// then holds the large grid, or the smallest where that would be too fine.
///
/// The font's cell is as tall as its size and half as wide. So every cell is on
/// whole pixels of the display, and no seam shows between two.
pub(in crate::app) fn font_px(window: (f64, f64), ratio: f64) -> f32 {
    // How many of the display's pixels are as wide as a cell, and half as tall.
    let pixel = |(columns, rows): (u16, u16)| {
        let across = window.0 * ratio / f64::from(columns);
        across.min(window.1 * ratio / f64::from(2 * rows)).floor()
    };
    let large = pixel(LARGE);
    let pixel = if large >= LEAST * ratio {
        large
    } else {
        pixel(MINIMUM)
    };
    (2.0 * pixel.max(1.0) / ratio) as f32
}
