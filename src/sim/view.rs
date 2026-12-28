//! What a seat may know: the game without its secrets.

use serde::{Deserialize, Serialize};

use super::{
    Colony, Crowd, Direction, Game, Journey, Odds, Phase, Plot, PlotId, Plotting, Rules, SEATS,
    Seat, SeatId, Turn,
};

/// What a seat may know about the game at one tick.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct View {
    /// What the Informant told the seat this round.
    pub tip: Option<Odds>,
    /// How many ticks have been played.
    pub tick: u64,
    /// Which way the seat is walking, if it is.
    pub walking: Option<Direction>,
    /// What the game is doing.
    pub phase: Phase,
    /// The colony, with the richness of the plots this seat surveyed and the plotters it
    /// hears.
    pub colony: Colony,
    /// Who is a person and not a bot, by seat.
    pub people: [bool; SEATS],
    /// Which people have gone on from what is up, where that ends once all of them have.
    pub ready: [bool; SEATS],
    /// The worlds that are done, and the next one once this one is.
    pub journey: Journey,
    /// What the humans got away with, once the game is over.
    pub humans: Option<Crowd>,
}

impl Phase {
    /// The turn that is on, if one is.
    #[must_use]
    pub const fn turn(&self) -> Option<&Turn> {
        match self {
            Self::Turn(turn) => Some(turn),
            _ => None,
        }
    }

    /// Whose turn or hunt it is, if it is someone's.
    #[must_use]
    pub const fn acting(&self) -> Option<SeatId> {
        match self {
            Self::Turn(turn) => Some(turn.seat),
            Self::Uprising(uprising) => uprising.hunter(),
            _ => None,
        }
    }

    /// The phase as `seat` may see it: what happened to a rival is the rival's
    /// business.
    fn seen_by(&self, seat: SeatId) -> Self {
        let mut phase = self.clone();
        if let Self::Turn(turn) = &mut phase
            && turn.seat != seat
        {
            (turn.incident, turn.was_spared) = (None, false);
            (turn.mind, turn.reading) = (None, 0);
        }
        phase
    }
}

impl Game {
    /// The rules it is played by, as they are on its world.
    #[must_use]
    pub const fn rules(&self) -> &Rules {
        &self.rules
    }

    /// The same without what a world changes.
    #[must_use]
    pub const fn given(&self) -> &Rules {
        &self.given
    }

    /// What it is doing.
    #[must_use]
    pub const fn phase(&self) -> &Phase {
        &self.phase
    }

    /// How far it is on its way from world to world.
    #[must_use]
    pub const fn journey(&self) -> &Journey {
        &self.journey
    }

    /// What `seat` may know. A seat that does not exist is not walking, and
    /// has found out nothing.
    #[must_use]
    pub fn view(&self, seat: SeatId) -> View {
        let mut colony = self.colony.clone();
        self.secrets.reveal(seat, &mut colony.plots);
        self.hush(seat, &mut colony.plots);
        View {
            tip: self.secrets.tip(seat),
            tick: self.tick,
            walking: self.walking.get(usize::from(seat.0)).copied().flatten(),
            phase: self.phase.seen_by(seat),
            colony,
            people: self.seats.map(|seat| matches!(seat, Seat::Person(_))),
            ready: self.ready,
            journey: self.journey.clone(),
            humans: (self.phase == Phase::Over).then_some(self.crowd),
        }
    }

    /// Leaves out who plots beyond where `seat` hears them. Where whispers carry only so
    /// far, that is round the seat's own cat, on its turn and outside.
    fn hush(&self, seat: SeatId, plots: &mut [Plot]) {
        let Some(earshot) = self.rules.unrest.earshot else {
            return;
        };
        let turn = self.phase.turn().filter(|turn| turn.seat == seat);
        let from = turn.and_then(Turn::plot);
        for (id, plot) in PlotId::all().zip(plots) {
            let is_heard = from.is_some_and(|from| from.steps_to(id) <= earshot);
            if !is_heard && let Some(human) = &mut plot.human {
                human.plotting = Plotting::No;
            }
        }
    }
}
