//! The land rush: everyone races a cursor, plot by plot, to a free one.

use serde::{Deserialize, Serialize};

use super::colony::{Colony, PlotId};
use super::event::{Event, count_down};
use super::rules::Rules;
use super::turn::{Asked, Refusal};
use super::{Direction, Input, SEATS, SeatId};

/// A claim that is not settled yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Claim {
    /// The plot it is on.
    pub plot: PlotId,
    /// Ticks until it is settled. Every claim on a plot is settled with the
    /// first one.
    pub left: u16,
}

/// A land rush being run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LandRush {
    /// Ticks left.
    pub left: u16,
    /// The plot each trader points at, by seat.
    pub cursors: [PlotId; SEATS],
    /// Ticks until a held key moves each cursor on.
    pub(in crate::sim) waits: [u16; SEATS],
    /// Each trader's claim, while one waits to be settled.
    pub claims: [Option<Claim>; SEATS],
    /// Who has their plot.
    pub has_plot: [bool; SEATS],
}

/// What the traders' keys did in a tick, by seat.
#[derive(Debug, Clone, Copy)]
pub(in crate::sim) struct Keys {
    /// The way held down at its end.
    pub held: [Option<Direction>; SEATS],
    /// The sign of each axis that was newly pressed, even if it is up again.
    pub pressed: [(i32, i32); SEATS],
    /// What the other keys were for.
    pub asked: [Asked; SEATS],
}

impl Keys {
    /// Keys that nobody has touched, with what each trader already held.
    pub(in crate::sim) fn holding(held: [Option<Direction>; SEATS]) -> Self {
        Self {
            held,
            pressed: [(0, 0); SEATS],
            asked: [Asked::default(); SEATS],
        }
    }

    /// Takes in one thing the trader in `seat` asked for.
    pub(in crate::sim) fn press(&mut self, seat: usize, input: Input) {
        match input {
            Input::Walk(way) => {
                let (x, y) = Direction::pressed(self.held[seat], way);
                let (old_x, old_y) = self.pressed[seat];
                self.pressed[seat] = (
                    if x == 0 { old_x } else { x },
                    if y == 0 { old_y } else { y },
                );
                self.held[seat] = way;
            }
            Input::Act => self.asked[seat].act = true,
            Input::Overwork | Input::Inspect | Input::Incite => {
                self.asked[seat].tend = Some(input);
            }
        }
    }
}

impl LandRush {
    /// A rush with every cursor on the port.
    pub(in crate::sim) const fn new(port: PlotId, rules: &Rules) -> Self {
        Self {
            left: rules.rush.ticks,
            cursors: [port; SEATS],
            waits: [rules.rush.step_ticks; SEATS],
            claims: [None; SEATS],
            has_plot: [false; SEATS],
        }
    }

    /// Plays one tick and returns whether the rush is still on.
    pub(in crate::sim) fn step(
        &mut self,
        keys: &Keys,
        colony: &mut Colony,
        rules: &Rules,
        events: &mut Vec<Event>,
    ) -> bool {
        for seat in 0..SEATS {
            self.point(seat, keys, rules.rush.step_ticks);
            if keys.asked[seat].act {
                self.claim(seat, colony, rules.rush.claim_ticks, events);
            }
        }
        let before = self.left;
        self.left = before.saturating_sub(1);
        count_down(before, self.left, events);
        for claim in self.claims.iter_mut().flatten() {
            claim.left = claim.left.saturating_sub(1);
        }
        self.settle(colony, events);
        self.left > 0
            && self.has_plot.contains(&false)
            && colony.plots.iter().any(super::Plot::is_free)
    }

    /// Moves a trader's cursor: at once for a press, and every `step_ticks` for
    /// a key that stays down.
    pub(in crate::sim) fn point(&mut self, seat: usize, keys: &Keys, step_ticks: u16) {
        if self.has_plot[seat] {
            return;
        }
        let wait = &mut self.waits[seat];
        *wait = wait.saturating_sub(1);
        let way = match (keys.pressed[seat], keys.held[seat]) {
            // A held key waits while its trader claims the plot they see.
            ((0, 0), Some(held)) if *wait == 0 && !keys.asked[seat].act => held.axes(),
            ((0, 0), _) => return,
            (pressed, _) => pressed,
        };
        *wait = step_ticks;
        self.cursors[seat] = self.cursors[seat].next(way);
    }

    /// Claims the plot a trader points at. A trader with a claim waiting has
    /// to wait for it.
    fn claim(&mut self, seat: usize, colony: &Colony, ticks: u16, events: &mut Vec<Event>) {
        if self.has_plot[seat] || self.claims[seat].is_some() {
            return;
        }
        let plot = self.cursors[seat];
        if !colony.plot(plot).is_free() {
            events.push(Event::Refused {
                seat: SeatId(seat as u8),
                refusal: Refusal::Taken,
            });
            return;
        }
        let first = self.claims.iter().flatten().find(|it| it.plot == plot);
        let left = first.map_or(ticks, |claim| claim.left);
        self.claims[seat] = Some(Claim { plot, left });
    }

    /// Settles every claim that is due, or all of them when time is up. The
    /// lowest standing gets the plot.
    fn settle(&mut self, colony: &mut Colony, events: &mut Vec<Event>) {
        let is_over = self.left == 0;
        for seat in colony.order {
            let index = usize::from(seat.0);
            let due = self.claims[index].take_if(|claim| is_over || claim.left == 0);
            let Some(Claim { plot, .. }) = due else {
                continue;
            };
            if colony.plot(plot).is_free() {
                colony.plot_mut(plot).owner = Some(seat);
                self.has_plot[index] = true;
                events.push(Event::Claimed { seat, plot });
            } else {
                let refusal = Refusal::Taken;
                events.push(Event::Refused { seat, refusal });
            }
        }
    }
}
