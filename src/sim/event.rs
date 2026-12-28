//! What happened in a tick, for whoever shows or sounds it.

use serde::{Deserialize, Serialize};

use super::colony::{Good, PlotId};
use super::happening::ColonyEvent;
use super::turn::{Deed, Refusal};
use super::unrest::Mood;
use super::walk::Position;
use super::{SeatId, TICKS_PER_SECOND};

/// The last seconds of a clock that are counted aloud.
const COUNTDOWN_SECONDS: u16 = 5;

/// One thing that happened in a tick. In a trade a party of `None` is the
/// store, and prices are in whole credits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Event {
    /// A trader got a plot in the land rush.
    Claimed {
        /// Who got it.
        seat: SeatId,
        /// Which one.
        plot: PlotId,
    },
    /// A trader did something on their turn.
    Did {
        /// Whose turn it is.
        seat: SeatId,
        /// What they did.
        deed: Deed,
        /// The plot they did it on, or `None` in the base.
        plot: Option<PlotId>,
    },
    /// A trader asked for something they can't do.
    Refused {
        /// Who asked.
        seat: SeatId,
        /// Why not.
        refusal: Refusal,
    },
    /// The Milk Bar paid a trader, and their turn is over.
    Won {
        /// Who won.
        seat: SeatId,
        /// How many credits.
        credits: i32,
    },
    /// A trader's credits brought in more, as the round opened.
    Interest {
        /// Whose.
        seat: SeatId,
        /// How many.
        credits: i32,
    },
    /// A trader's humans had soup as the round opened.
    Fed {
        /// Whose.
        seat: SeatId,
        /// Units of Nepeta it took, one for each human who had some.
        units: i32,
    },
    /// The humans' mood is another one this round.
    MoodChanged {
        /// What it was.
        from: Mood,
        /// What it is.
        to: Mood,
    },
    /// The humans took something from a trader.
    Stolen {
        /// Whose it was.
        seat: SeatId,
        /// What.
        good: Good,
        /// How many units.
        units: i32,
    },
    /// A plotter saw to it that their plot makes nothing this round.
    Sabotaged {
        /// Whose plot it is.
        seat: SeatId,
        /// Which one.
        plot: PlotId,
    },
    /// The humans have risen, and this many of them left their plots.
    Rose(u8),
    /// A trader pounced on a human, who is Rations now.
    Caught {
        /// Who pounced.
        seat: SeatId,
        /// Where.
        at: Position,
    },
    /// A trader pounced on nothing.
    Missed {
        /// Who pounced.
        seat: SeatId,
        /// Where.
        at: Position,
    },
    /// A human got away, with whatever they could carry.
    Escaped {
        /// Whose human it was.
        owner: SeatId,
        /// Who was after them.
        hunter: SeatId,
        /// What they took.
        good: Good,
        /// How many units.
        units: i32,
    },
    /// A turn ended before its human had a place, and the human left.
    Strayed(SeatId),
    /// A trader had too little for their cat, humans or plots.
    Short {
        /// Who.
        seat: SeatId,
        /// Of what: Rations or Power.
        good: Good,
        /// How many of them went without.
        units: i32,
    },
    /// A salvage beacon lit up on the map.
    BeaconLit,
    /// A cat got to the beacon first.
    Salvaged {
        /// Whose.
        seat: SeatId,
        /// What it paid them.
        credits: i32,
    },
    /// Something happened to the whole colony.
    Happened(ColonyEvent),
    /// Every plot that made at least this many units shows that many.
    Produced(u8),
    /// All that the plots made has shown, and everyone has theirs.
    Harvested,
    /// The best bid rose to this price.
    Bid(i32),
    /// The best ask fell to this price.
    Ask(i32),
    /// One unit changed hands.
    Traded {
        /// Who bought it.
        buyer: Option<SeatId>,
        /// Who sold it.
        seller: Option<SeatId>,
        /// What it cost.
        price: i32,
    },
    /// The store sold its last unit.
    SoldOut,
    /// The clock has this many seconds left. Only the last few say so.
    Countdown(u16),
    /// An auction closed.
    AuctionClosed,
    /// A plot's sale is over.
    Auctioned {
        /// Which plot.
        plot: PlotId,
        /// Who bought it and for how many credits, if anyone did.
        won: Option<(SeatId, i32)>,
    },
    /// The round's last auction closed, and standings were counted.
    RoundClosed,
    /// That was the last round, and the game is over.
    GameOver,
}

/// Says so when a clock that goes from `before` to `left` ticks starts one of
/// its last seconds.
pub(in crate::sim) fn count_down(before: u16, left: u16, events: &mut Vec<Event>) {
    let seconds = |ticks: u16| ticks.div_ceil(TICKS_PER_SECOND as u16);
    if left > 0 && seconds(left) < seconds(before) && seconds(left) <= COUNTDOWN_SECONDS {
        events.push(Event::Countdown(seconds(left)));
    }
}
