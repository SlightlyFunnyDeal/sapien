//! Which human is which. The rules don't tell one from another, but the cats'
//! humans keep their looks from the Depot's stall to their plot and back.

use crate::sim::{Deed, Event, PLOTS, Phase, PlotId, View};

/// The looks of the human being led, and of whoever was last put on each plot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::game) struct Faces {
    led: usize,
    placed: [usize; PLOTS],
}

impl Default for Faces {
    fn default() -> Self {
        Self {
            led: 0,
            placed: std::array::from_fn(|plot| plot),
        }
    }
}

impl Faces {
    /// What the human a cat has with it looks like.
    pub const fn led(&self) -> usize {
        self.led
    }

    /// Who works on `plot`, or left it last.
    pub fn on(&self, plot: PlotId) -> usize {
        self.placed[usize::from(plot.0)]
    }

    /// Follows what the trader whose turn it is did with their human. Nobody is known where
    /// the ship is coming in.
    pub fn follow(&mut self, view: &View, events: &[Event]) {
        if matches!(view.phase, Phase::Arrival(_)) {
            *self = Self::default();
        }
        for event in events {
            if let Event::Did { deed, plot, .. } = event {
                self.note(*deed, view.colony.depot, *plot);
            }
        }
    }

    /// Takes note of a deed done with `depot` humans left in the stalls, on `plot` if
    /// it was done outside.
    fn note(&mut self, deed: Deed, depot: i32, plot: Option<PlotId>) {
        match (deed, plot) {
            // The stall that emptied is the one after those still taken.
            (Deed::Buy, _) => self.led = depot.max(0) as usize,
            (Deed::Place | Deed::PickUp, Some(plot)) => {
                std::mem::swap(&mut self.led, &mut self.placed[usize::from(plot.0)]);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bots::Temper;
    use crate::host::{Host, Player};
    use crate::sim::{Rules, SeatId, World, WorldId};

    #[test]
    fn a_human_looks_the_same_when_they_are_picked_up_again() {
        let mut faces = Faces {
            led: 0,
            placed: [0; PLOTS],
        };
        let (field, hill) = (Some(PlotId(5)), Some(PlotId(6)));
        faces.note(Deed::Buy, 11, None);
        faces.note(Deed::Place, 11, field);
        faces.note(Deed::Buy, 10, None);
        assert_eq!(faces.led(), 10);
        faces.note(Deed::Place, 10, field);
        assert_eq!(faces.led(), 11, "the two change over");
        faces.note(Deed::Place, 10, hill);
        faces.note(Deed::PickUp, 10, field);
        assert_eq!(faces.led(), 10);
        faces.note(Deed::Upgrade, 3, None);
        assert_eq!(faces.led(), 10);
        faces.note(Deed::PickUp, 10, hill);
        assert_eq!(faces.led(), 11);
    }

    #[test]
    fn nobody_is_known_on_a_new_world() {
        let players = SeatId::ALL.map(|_| Player::Bot(Temper::Steward));
        let host = Host::new(
            Rules::standard(),
            &World::of(WorldId::default()),
            players,
            7,
        );
        let mut faces = Faces {
            led: 3,
            placed: [2; PLOTS],
        };
        faces.follow(&host.view(SeatId::FIRST), &[]);
        assert_eq!(faces, Faces::default(), "the ship is coming in");
    }
}
