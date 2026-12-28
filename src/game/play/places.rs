//! Where everyone is on screen, between a tick ago and now.

use super::{Play, TICK, market};
use crate::sim::{
    Loose, Market, Phase, Place, PlotId, Position, SUBPIXELS, SeatId, UprisingStage, View,
};

/// Where on screen the cat whose turn it is stands, in the rules' pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::game) struct Walker {
    pub seat: SeatId,
    pub is_in_port: bool,
    /// Whether it is on all fours, after a human.
    pub is_hunting: bool,
    /// The ground between its feet.
    pub feet: (f32, f32),
    /// Which way it moved in the last tick, right and down.
    pub step: (i32, i32),
}

/// Whose turn or hunt it is and where their cat is, if it is someone's.
fn whereabouts(view: &View) -> Option<(SeatId, Place)> {
    match &view.phase {
        Phase::Turn(turn) => Some((turn.seat, turn.place)),
        Phase::Uprising(uprising) => match uprising.stage {
            UprisingStage::Hunt(hunt) => Some((hunt.seat, Place::Map(hunt.at))),
            _ => None,
        },
        _ => None,
    }
}

/// A place in the rules' pixels.
pub(in crate::game) fn pixels(at: Position) -> (f32, f32) {
    let pixels = |units: i32| units as f32 / SUBPIXELS as f32;
    (pixels(at.x), pixels(at.y))
}

impl Play {
    /// Where between a tick ago and now to draw something, as far along as
    /// the clock is into the next tick.
    pub fn between(&self, from: f32, to: f32) -> f32 {
        let along = self.carry.as_secs_f32() / TICK.as_secs_f32();
        from + (to - from) * along
    }

    /// Where to draw something that went from one place to another, in the
    /// rules' pixels.
    fn along(&self, from: Position, to: Position) -> (f32, f32) {
        let (from, to) = (pixels(from), pixels(to));
        (self.between(from.0, to.0), self.between(from.1, to.1))
    }

    /// Everyone who is loose and to be seen: all of them as they rise, and then
    /// those in the hunt that is on. With each is where to draw them and whether
    /// they move left or right.
    pub fn loose(&self) -> Vec<(Loose, (f32, f32), i32)> {
        let Phase::Uprising(now) = &self.now.phase else {
            return Vec::new();
        };
        let before = match &self.before.phase {
            Phase::Uprising(before) => &*before.loose,
            _ => &[],
        };
        let hunter = now.hunter();
        let is_shown = |human: &&Loose| hunter.is_none_or(|seat| human.hunter == seat);
        let shown = now.loose.iter().filter(is_shown);
        shown
            .map(|human| {
                let was = before.iter().find(|was| was.from == human.from);
                let from = was.map_or(human.at, |was| was.at);
                let step = (human.at.x - from.x).signum();
                (*human, self.along(from, human.at), step)
            })
            .collect()
    }

    /// The cat whose turn or hunt it is, if it is someone's.
    pub fn walker(&self) -> Option<Walker> {
        let (seat, place) = whereabouts(&self.now)?;
        let before = whereabouts(&self.before).filter(|before| before.0 == seat);
        let before = before.map_or(place, |before| before.1);
        let (from, to) = match (before, place) {
            (Place::Port(from), Place::Port(to)) | (Place::Map(from), Place::Map(to)) => (from, to),
            // In or out is not a walk between two places on one screen.
            (_, Place::Port(to) | Place::Map(to)) => (to, to),
        };
        Some(Walker {
            seat,
            is_in_port: matches!(place, Place::Port(_)),
            is_hunting: matches!(self.now.phase, Phase::Uprising(_)),
            feet: self.along(from, to),
            step: ((to.x - from.x).signum(), (to.y - from.y).signum()),
        })
    }

    /// The plot a trader points at in a land rush, while they still want one.
    pub fn cursor(&self, seat: SeatId) -> Option<PlotId> {
        let Phase::LandRush(rush) = &self.now.phase else {
            return None;
        };
        let index = usize::from(seat.0);
        (!rush.has_plot[index]).then_some(rush.cursors[index])
    }

    /// How high a trader's line is on the track, from 0 at the bottom to 1 at
    /// the top, and whether it is moving. A trader without an offer is just
    /// outside.
    pub fn height(&self, seat: SeatId) -> (f32, bool) {
        let height = |market: &Market| {
            let track = (market.high - market.low).max(1) as f32;
            (market.trader(seat).line - market.low) as f32 / track
        };
        let Some(now) = self.market() else {
            return (0.0, false);
        };
        let side = |market: &Market| (market.lot, market.trader(seat).side);
        let to = height(now);
        // A new auction or side is a new place to stand, not a walk there.
        let from = market(&self.before)
            .filter(|before| side(before) == side(now))
            .map_or(to, height);
        (self.between(from, to), from.to_bits() != to.to_bits())
    }
}
