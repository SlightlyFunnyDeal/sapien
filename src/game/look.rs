//! The box a person moves over the map to look at plots while a rival takes a turn, or
//! while the game waits after an event or a harvest. It is this client's alone: the rules
//! never hear of it.

use std::time::Duration;

use bevy_app::App;
use bevy_ecs::prelude::{Res, ResMut, Resource};
use bevy_time::Time;

use super::play::{Play, SEAT};
use crate::sim::{Direction, Phase, PlotId};

/// How long the map stays up without a key.
const PATIENCE: Duration = Duration::from_secs(5);

/// The plot last looked at, and how much longer the map stays up for it.
#[derive(Resource, Debug, Default)]
pub(in crate::game) struct Look {
    at: Option<PlotId>,
    left: Duration,
}

impl Look {
    /// The plot being looked at, if one is.
    pub fn plot(&self) -> Option<PlotId> {
        self.at.filter(|_| !self.left.is_zero())
    }

    /// Brings up the map where it was left, or on the base the first time, and
    /// from then on moves the box a plot each time.
    pub fn go(&mut self, way: Direction, play: &Play) {
        let on = self.plot().map(|plot| plot.next(way.axes()));
        self.at = on.or(self.at).or(Some(play.view().colony.port));
        self.left = PATIENCE;
    }

    /// Goes back to watching.
    pub const fn stop(&mut self) {
        self.left = Duration::ZERO;
    }
}

/// Whether the walking keys are free to look round with: in a rival's turn, and once an
/// event or a harvest has all been shown and is there to be read.
pub(in crate::game) fn is_free(play: &Play) -> bool {
    match &play.view().phase {
        Phase::Turn(turn) => turn.seat != SEAT,
        phase => phase.is_pause(),
    }
}

/// Goes back to watching when no key has moved the box for a while, and when
/// the keys are not free any more.
pub(in crate::game) fn tire(time: Res<Time>, play: Res<Play>, mut look: ResMut<Look>) {
    look.left = if is_free(&play) {
        look.left.saturating_sub(time.delta())
    } else {
        Duration::ZERO
    };
}

pub(in crate::game) fn install(app: &mut App) {
    app.init_resource::<Look>();
}
