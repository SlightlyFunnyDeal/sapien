//! Seats counted from another one. Whoever reads a view that was turned to their seat
//! has the first one in it, whichever they have in the game.
//!
//! What holds seats is taken apart here field by field, so a new field doesn't compile
//! until it is clear whether it has to turn too.

use super::{
    Colony, Done, Event, Hunt, Journey, LandRush, Loose, Market, Meeting, Phase, Plot, SEATS,
    SeatId, Turn, Uprising, UprisingStage, View,
};

impl SeatId {
    /// This seat's number when `first` is the first one and the others follow it round.
    #[must_use]
    pub const fn counted_from(self, first: Self) -> Self {
        let seats = SEATS as u8;
        Self((self.0 % seats + seats - first.0 % seats) % seats)
    }

    fn turn_to(&mut self, first: Self) {
        *self = self.counted_from(first);
    }
}

/// Turns something each seat has one of.
fn turn_each<T>(all: &mut [T; SEATS], first: SeatId) {
    all.rotate_left(usize::from(first.0) % SEATS);
}

impl View {
    /// The same view with every seat counted from `first`.
    #[must_use]
    pub fn turned_to(mut self, first: SeatId) -> Self {
        let Self {
            tip: _,
            tick: _,
            walking: _,
            phase,
            colony,
            people,
            ready,
            journey: Journey { done, next: _ },
            humans: _,
        } = &mut self;
        phase.turn_to(first);
        colony.turn_to(first);
        turn_each(people, first);
        turn_each(ready, first);
        for Done {
            world: _,
            standings,
        } in done
        {
            turn_each(standings, first);
        }
        self
    }
}

impl Colony {
    fn turn_to(&mut self, by: SeatId) {
        let Self {
            world: _,
            round: _,
            order,
            port: _,
            plots,
            cats,
            holdings,
            first,
            prices: _,
            store: _,
            depot: _,
            human_price: _,
            mood: _,
            happening: _,
            beacon: _,
        } = self;
        for seat in order {
            seat.turn_to(by);
        }
        for plot in plots {
            plot.turn_to(by);
        }
        turn_each(cats, by);
        turn_each(holdings, by);
        first.turn_to(by);
    }
}

impl Phase {
    fn turn_to(&mut self, first: SeatId) {
        match self {
            Self::LandRush(rush) => rush.turn_to(first),
            Self::Turn(turn) => turn.turn_to(first),
            Self::Uprising(uprising) => uprising.turn_to(first),
            Self::Auction(market) => market.turn_to(first),
            Self::Arrival(_)
            | Self::Departure(_)
            | Self::Standings { left: _ }
            | Self::Happening { scene: _, left: _ }
            | Self::Production(_)
            | Self::Over => {}
        }
    }
}

impl Plot {
    fn turn_to(&mut self, first: SeatId) {
        let Self {
            terrain: _,
            owner,
            human: _,
            produced: _,
            richness: _,
        } = self;
        if let Some(seat) = owner {
            seat.turn_to(first);
        }
    }
}

impl Turn {
    fn turn_to(&mut self, first: SeatId) {
        let Self {
            seat,
            place: _,
            hands: _,
            clock: _,
            ticks: _,
            offer: _,
            has_incited: _,
            incident: _,
            was_spared: _,
            mind: _,
            reading: _,
        } = self;
        seat.turn_to(first);
    }
}

impl LandRush {
    fn turn_to(&mut self, first: SeatId) {
        let Self {
            left: _,
            cursors,
            waits,
            claims,
            has_plot,
        } = self;
        turn_each(cursors, first);
        turn_each(waits, first);
        turn_each(claims, first);
        turn_each(has_plot, first);
    }
}

impl Uprising {
    fn turn_to(&mut self, first: SeatId) {
        let Self {
            stage,
            loose,
            hauls,
        } = self;
        for human in loose {
            let Loose {
                from: _,
                owner,
                worker: _,
                hunter,
                at: _,
                way: _,
            } = human;
            owner.turn_to(first);
            hunter.turn_to(first);
        }
        turn_each(hauls, first);
        match stage {
            UprisingStage::Hunt(Hunt {
                seat,
                at: _,
                clock: _,
                rest: _,
            }) => seat.turn_to(first),
            UprisingStage::Outbreak(_)
            | UprisingStage::Dust(_)
            | UprisingStage::Report { left: _ } => {}
        }
    }
}

impl Market {
    fn turn_to(&mut self, by: SeatId) {
        let Self {
            lot: _,
            stage: _,
            stage_ticks: _,
            price: _,
            low: _,
            high: _,
            store_sells: _,
            store: _,
            is_off_world: _,
            traders,
            meeting,
            first,
            answered: _,
        } = self;
        turn_each(traders, by);
        first.turn_to(by);
        if let Some(Meeting {
            buyer,
            seller,
            units: _,
            wait: _,
        }) = meeting
        {
            for seat in buyer.iter_mut().chain(seller) {
                seat.turn_to(by);
            }
        }
    }
}

impl Event {
    /// The same event with every seat counted from `first`.
    #[must_use]
    pub fn turned_to(mut self, first: SeatId) -> Self {
        for seat in self.seats() {
            seat.turn_to(first);
        }
        self
    }

    /// Every seat that is named in it.
    fn seats(&mut self) -> Vec<&mut SeatId> {
        match self {
            Self::Escaped {
                owner,
                hunter,
                good: _,
                units: _,
            } => vec![owner, hunter],
            Self::Traded {
                buyer,
                seller,
                price: _,
            } => buyer.iter_mut().chain(seller).collect(),
            Self::Auctioned { plot: _, won } => won.iter_mut().map(|(seat, _)| seat).collect(),
            _ => self.seat().into_iter().collect(),
        }
    }

    /// The seat that is named in it, if it can only be one.
    const fn seat(&mut self) -> Option<&mut SeatId> {
        match self {
            Self::Claimed { seat, plot: _ }
            | Self::Did {
                seat,
                deed: _,
                plot: _,
            }
            | Self::Refused { seat, refusal: _ }
            | Self::Won { seat, credits: _ }
            | Self::Interest { seat, credits: _ }
            | Self::Fed { seat, units: _ }
            | Self::Stolen {
                seat,
                good: _,
                units: _,
            }
            | Self::Sabotaged { seat, plot: _ }
            | Self::Caught { seat, at: _ }
            | Self::Missed { seat, at: _ }
            | Self::Short {
                seat,
                good: _,
                units: _,
            }
            | Self::Salvaged { seat, credits: _ }
            | Self::Strayed(seat) => Some(seat),
            Self::Escaped { .. }
            | Self::Traded { .. }
            | Self::Auctioned { .. }
            | Self::MoodChanged { from: _, to: _ }
            | Self::Rose(_)
            | Self::BeaconLit
            | Self::Happened(_)
            | Self::Produced(_)
            | Self::Harvested
            | Self::Bid(_)
            | Self::Ask(_)
            | Self::SoldOut
            | Self::Countdown(_)
            | Self::AuctionClosed
            | Self::RoundClosed
            | Self::GameOver => None,
        }
    }
}
