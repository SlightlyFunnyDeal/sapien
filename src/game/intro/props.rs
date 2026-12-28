//! What the story is told with: the machine, and the parasite under a lens.

use crate::game::art::{self, MACHINE, PARASITE};
use crate::game::sketch::Sketch;
use crate::game::sprite;

/// What the machine is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Machine {
    Ready,
    /// Asked by too many at once.
    Busy,
    Content,
}

/// How far the slide goes from its middle, without the rim.
const RADIUS: usize = 30;
/// Where each parasite is, from the middle of the slide.
const PARASITES: [(isize, isize); 9] = [
    (-17, -15),
    (3, -20),
    (12, -7),
    (-6, -6),
    (-21, 1),
    (7, 5),
    (-10, 11),
    (4, 16),
    (15, 7),
];

impl Sketch<'_> {
    /// A sprite in the colours of the story's own things.
    pub(super) fn prop(&mut self, at: (usize, usize), sprite: &str) {
        self.stamp(at, sprite, &art::palette(&self.art.story.props));
    }

    /// The machine, 32 wide and 44 tall.
    pub(super) fn machine(&mut self, at: (usize, usize), doing: Machine) {
        let story = &self.art.story;
        let lamps = match doing {
            Machine::Ready => None,
            Machine::Busy => Some(self.art.human.lens),
            Machine::Content => Some(story.glow),
        };
        let mut palette = art::palette(&story.machine);
        if let Some(lamps) = lamps {
            let inks = palette.iter_mut();
            inks.filter(|(ink, _)| ink.is_ascii_digit())
                .for_each(|(_, colour)| *colour = lamps.into());
        }
        self.stamp(at, MACHINE, &palette);
    }

    /// A round slide in the rim of a lens, with the first `seen` of its parasites.
    pub(super) fn slide(&mut self, middle: (usize, usize), seen: usize) {
        let rim = RADIUS + 3;
        let square = |it: usize| (2 * it + 1).abs_diff(2 * rim).pow(2);
        for (x, y) in (0..2 * rim).flat_map(|y| (0..2 * rim).map(move |x| (x, y))) {
            let within = |radius: usize| square(x) + square(y) <= 4 * radius * radius;
            let colour = if within(RADIUS) {
                self.art.story.slide
            } else if within(RADIUS + 1) {
                self.art.human.joint
            } else if within(rim) {
                self.art.human.steel
            } else {
                continue;
            };
            self.fill((middle.0 + x - rim, middle.1 + y - rim), (1, 1), colour);
        }
        let palette = art::palette(&self.art.story.props);
        for (index, (x, y)) in PARASITES.into_iter().take(seen).enumerate() {
            let mut rows = self.size.rows(PARASITE);
            if index % 2 == 0 {
                rows.reverse();
            }
            if index % 3 == 0 {
                rows = sprite::mirrored(&rows);
            }
            let at = (
                middle.0.saturating_add_signed(x),
                middle.1.saturating_add_signed(y),
            );
            self.paint.stamp(self.at(at), &rows, &palette);
        }
    }
}
