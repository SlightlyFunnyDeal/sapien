//! The strokes a picture is made of. Places are in pixels of a halved sprite, and
//! a large window draws everything at twice that.

use plurimus::ratatui_core::style::Color;

use super::art::{Art, CAT_OUTSIDE, CAT_WALK};
use super::letters::{self, Alphabet, INK};
use super::paint::Paint;
use super::sprite::SpriteSize;
use super::{colony, cursors};
use crate::sim::{Cat, Good, Plot, Race, Suit, Terrain, WorldId};

/// How large a picture is.
pub(in crate::game) const PICTURE: (usize, usize) = (56, 48);

/// The side of a plot.
pub(in crate::game) const PLOT: usize = 16;

/// A cat of this race in this suit.
pub(in crate::game) const fn cat(race: Race, suit: Suit) -> Cat {
    Cat { race, suit }
}

/// What a picture is drawn with, and where in the painting its corner is.
pub(in crate::game) struct Sketch<'a> {
    pub art: &'a Art,
    /// The world the book speaks of.
    pub world: WorldId,
    pub size: SpriteSize,
    pub paint: &'a mut Paint,
    pub corner: (usize, usize),
}

impl Sketch<'_> {
    pub fn at(&self, (x, y): (usize, usize)) -> (usize, usize) {
        let factor = self.size.factor();
        (self.corner.0 + x * factor, self.corner.1 + y * factor)
    }

    pub fn fill(&mut self, at: (usize, usize), size: (usize, usize), colour: impl Into<Color>) {
        let factor = self.size.factor();
        let size = (size.0 * factor, size.1 * factor);
        self.paint.fill(self.at(at), size, colour.into());
    }

    /// Fills the whole picture.
    pub fn floor(&mut self, colour: impl Into<Color>) {
        self.fill((0, 0), PICTURE, colour);
    }

    /// Fills it with the world's ground.
    pub fn ground(&mut self) {
        self.floor(self.art.field(self.world).ground);
    }

    pub fn stamp(&mut self, at: (usize, usize), sprite: &str, palette: &[(char, Color)]) {
        self.paint
            .stamp(self.at(at), &self.size.rows(sprite), palette);
    }

    /// Rows drawn in one colour where they are not clear.
    pub fn mark(&mut self, at: (usize, usize), rows: &[String], colour: impl Into<Color>) {
        let rows = letters::enlarged(rows, self.size.factor());
        self.paint
            .stamp(self.at(at), &rows, &[(INK, colour.into())]);
    }

    pub fn print(&mut self, at: (usize, usize), text: &str, colour: impl Into<Color>) {
        self.mark(at, &Alphabet::Print.rows(text), colour);
    }

    /// Prints with the middle of the text at a place.
    pub fn label(&mut self, (middle, top): (usize, usize), text: &str, colour: impl Into<Color>) {
        let left = middle.saturating_sub(Alphabet::Print.width(text) / 2);
        self.print((left, top), text, colour);
    }

    /// A cat in the base, its top left at a place.
    pub fn cat(&mut self, at: (usize, usize), cat: Cat) {
        self.stamp(at, CAT_WALK[0], &self.art.cat_palette(cat));
    }

    pub fn cat_outside(&mut self, at: (usize, usize), cat: Cat) {
        self.stamp(at, CAT_OUTSIDE[0], &self.art.cat_palette(cat));
    }

    /// A plot, owned by whoever wears `suit`.
    pub fn plot(&mut self, at: (usize, usize), plot: Plot, suit: Option<Suit>) {
        // A vent keeps its own plot warm.
        let is_warm = self.world == WorldId::IceMoon && plot.terrain == Some(Terrain::Fertile);
        let rows = colony::plot_rows(self.size, self.world, (plot, is_warm), suit);
        self.paint
            .stamp(self.at(at), &rows, &colony::palette(self.art, self.world));
    }

    /// A trader's box round a plot, inside as many others as there are.
    pub fn cursor(&mut self, at: (usize, usize), inside: usize, colour: impl Into<Color>) {
        let (factor, inset) = (self.size.factor(), 2 * inside);
        let rows = cursors::outline((PLOT - 2 * inset) * factor, 2 * factor);
        let at = self.at((at.0 + inset, at.1 + inset));
        self.paint
            .stamp(at, &rows, &[(cursors::INK, colour.into())]);
    }

    pub fn icon(&mut self, at: (usize, usize), good: Good) {
        let job = self.art.jobs[good as usize].colour;
        self.mark(at, &letters::icon(good as usize), job);
    }
}
