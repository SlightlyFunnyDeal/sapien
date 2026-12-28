//! The market: an auction of one good, with a choice of sides first, or of one
//! plot, for which everyone bids.

mod auction;
mod price;
#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

use super::colony::{Colony, Good, PlotId};
use super::event::{Event, count_down};
use super::rules::{MarketRules, Rules};
use super::{SEATS, SeatId};

pub(in crate::sim) use price::{next_price, percent};

/// How many price units make one credit. Lines are in these.
pub const CREDIT: i32 = 256;

/// Which way a trader trades.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Side {
    /// Walks up from the bottom to raise a bid.
    Buy,
    /// Walks down from the top to lower an ask.
    Sell,
}

/// What an auction sells.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Lot {
    /// Units of a good, one at a time.
    Good(Good),
    /// A plot, to the highest bid when the time ends.
    Plot(PlotId),
}

/// What an auction is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stage {
    /// Traders choose a side, or look at the plot for sale, with this many
    /// ticks left.
    Declare(u16),
    /// Lines move, with this many ticks left.
    Auction(u16),
}

/// One trader at the market.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trader {
    /// Money in hand.
    pub credits: i32,
    /// Units in hand.
    pub stock: i32,
    /// Units they will use next round as things stand.
    pub need: i32,
    /// What they had in all as the auctions opened. Ties go to the lowest.
    pub standing: i32,
    /// Which way they trade.
    pub side: Side,
    /// The price they stand at, in 1/256 of a credit. Just outside the
    /// market's `low` or `high` is no offer.
    pub line: i32,
    /// Units the store has taken from them.
    pub sold_to_store: i32,
    /// How much less the store charges them and how much more it pays, in percent.
    pub favour: u16,
}

/// A buyer and a seller standing level. `None` is the store.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Meeting {
    /// Who buys.
    pub buyer: Option<SeatId>,
    /// Who sells.
    pub seller: Option<SeatId>,
    /// Units they have traded without parting.
    pub(in crate::sim) units: u16,
    /// Ticks until the next unit.
    pub(in crate::sim) wait: u16,
}

/// An auction being played. All of it is public: an auction hides nothing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Market {
    /// What is sold.
    pub lot: Lot,
    /// What the auction is doing.
    pub stage: Stage,
    /// How many ticks the stage started with.
    pub stage_ticks: u16,
    /// The market price, or the lowest bid for a plot, in credits.
    pub price: i32,
    /// The lowest price in view, in 1/256 of a credit. The store buys here
    /// until bids climb past its selling price.
    pub low: i32,
    /// The highest price in view, in 1/256 of a credit. The store sells here
    /// while it has stock.
    pub high: i32,
    /// What the store charges, in 1/256 of a credit, or 0 for a plot.
    pub store_sells: i32,
    /// Units the store has.
    pub store: i32,
    /// Whether the store is a buyer off the world, who never sells.
    pub is_off_world: bool,
    /// The traders, by seat.
    pub traders: [Trader; SEATS],
    /// The deal being made, if two parties stand level.
    pub meeting: Option<Meeting>,
    /// The last bid for a plot that gave everyone time to answer it, in 1/256
    /// of a credit.
    pub(in crate::sim) answered: Option<i32>,
    /// The seat that comes first of two that are level, as in the colony.
    pub(in crate::sim) first: SeatId,
}

impl Market {
    /// Opens the auction of `good`, with everyone who has more than they need
    /// selling.
    pub(in crate::sim) fn open(good: Good, colony: &Colony, rules: &Rules) -> Self {
        let price = colony.prices[good as usize];
        let traders = SeatId::ALL.map(|seat| Trader {
            stock: colony.holding(seat).stock[good as usize],
            need: colony.demand(seat, good, rules),
            favour: colony.edge(seat, rules).store,
            ..Trader::buyer(seat, colony)
        });
        let rules = &rules.market;
        let high = percent(price * CREDIT, rules.store_sells);
        let mut market = Self {
            lot: Lot::Good(good),
            stage: Stage::Declare(rules.declare_ticks),
            stage_ticks: rules.declare_ticks,
            price,
            low: percent(price * CREDIT, rules.good(good).store_buys),
            high,
            store_sells: high,
            store: colony.store[good as usize],
            is_off_world: rules.good(good).is_off_world,
            traders,
            meeting: None,
            answered: None,
            first: colony.first,
        };
        let (buyers, sellers) = (market.outside(Side::Buy), market.outside(Side::Sell));
        for trader in &mut market.traders {
            (trader.side, trader.line) = if trader.stock > trader.need {
                (Side::Sell, sellers)
            } else {
                (Side::Buy, buyers)
            };
        }
        market
    }

    /// Opens the sale of a free plot, with everyone waiting to bid.
    pub(in crate::sim) fn sell(plot: PlotId, colony: &Colony, rules: &MarketRules) -> Self {
        let low = i32::from(rules.sale.opening) * CREDIT;
        let mut market = Self {
            lot: Lot::Plot(plot),
            stage: Stage::Declare(rules.declare_ticks),
            stage_ticks: rules.declare_ticks,
            price: rules.sale.opening.into(),
            low,
            high: low + i32::from(rules.sale.span) * CREDIT,
            store_sells: 0,
            store: 0,
            is_off_world: false,
            traders: SeatId::ALL.map(|seat| Trader::buyer(seat, colony)),
            meeting: None,
            answered: None,
            first: colony.first,
        };
        let outside = market.outside(Side::Buy);
        for trader in &mut market.traders {
            trader.line = outside;
        }
        market
    }

    /// Whether there is anything to auction: somebody or the store has some.
    pub(in crate::sim) fn has_any(good: Good, colony: &Colony) -> bool {
        let in_hand = |seat| colony.holding(seat).stock[good as usize] > 0;
        colony.store[good as usize] > 0 || SeatId::ALL.into_iter().any(in_hand)
    }

    /// Plays one tick. `climbs` is which way each trader walks, 1 up and -1
    /// down. Returns whether the auction is still on.
    pub(in crate::sim) fn step(
        &mut self,
        climbs: [i32; SEATS],
        rules: &MarketRules,
        events: &mut Vec<Event>,
    ) -> bool {
        match self.stage {
            Stage::Declare(left) => {
                self.declare(climbs);
                if let left @ 1.. = left.saturating_sub(1) {
                    self.stage = Stage::Declare(left);
                } else {
                    self.stage = Stage::Auction(rules.auction_ticks);
                    self.stage_ticks = rules.auction_ticks;
                }
                true
            }
            Stage::Auction(before) => {
                let is_busy = self.trade(climbs, rules, events);
                let last_call = match self.lot {
                    Lot::Good(_) => 0,
                    Lot::Plot(_) => rules.sale.last_call_ticks,
                };
                let is_calm = is_busy || before <= last_call;
                let spent = if is_calm { 1 } else { rules.idle_rush };
                let mut left = before.saturating_sub(spent);
                if self.has_raise(rules) {
                    left = left.max(last_call);
                }
                self.stage = Stage::Auction(left);
                count_down(before, left, events);
                if left == 0 {
                    self.meeting = None;
                    events.push(Event::AuctionClosed);
                }
                left > 0
            }
        }
    }

    /// Writes down in the colony what everyone has now, and whose the plot is
    /// once its sale is over.
    pub(in crate::sim) fn settle(&self, colony: &mut Colony, events: &mut Vec<Event>) {
        let good = match self.lot {
            Lot::Good(good) => good as usize,
            Lot::Plot(plot) if self.stage == Stage::Auction(0) => {
                let won = self.leader();
                if let Some((seat, price)) = won {
                    colony.holding_mut(seat).credits -= price;
                    colony.plot_mut(plot).owner = Some(seat);
                }
                events.push(Event::Auctioned { plot, won });
                return;
            }
            Lot::Plot(_) => return,
        };
        for (holding, trader) in colony.holdings.iter_mut().zip(&self.traders) {
            (holding.credits, holding.stock[good]) = (trader.credits, trader.stock);
        }
        colony.store[good] = self.store;
    }

    /// Whether the store would take another unit from `seat` this round.
    ///
    /// # Panics
    ///
    /// Panics for a seat the game does not have.
    #[must_use]
    pub fn store_takes(&self, seat: SeatId, rules: &MarketRules) -> bool {
        self.is_off_world || self.trader(seat).sold_to_store < rules.store_limit.into()
    }

    /// The time left in this stage, in ticks.
    #[must_use]
    pub const fn left(&self) -> u16 {
        match self.stage {
            Stage::Declare(left) | Stage::Auction(left) => left,
        }
    }

    /// The price `seat` offers, in 1/256 of a credit, or `None` while they wait
    /// outside.
    ///
    /// # Panics
    ///
    /// Panics for a seat the game does not have.
    #[must_use]
    pub fn offer(&self, seat: SeatId) -> Option<i32> {
        let Trader { side, line, .. } = *self.trader(seat);
        let is_inside = match side {
            Side::Buy => line >= self.low,
            Side::Sell => line <= self.high,
        };
        is_inside.then_some(line)
    }

    /// The price the store sells at now, in 1/256 of a credit, while it has
    /// stock.
    #[must_use]
    pub fn store_ask(&self) -> Option<i32> {
        (self.store > 0).then_some(self.high)
    }

    /// The price the store buys at now, in 1/256 of a credit, until bids climb
    /// past its own selling price.
    #[must_use]
    pub fn store_bid(&self) -> Option<i32> {
        (self.high == self.store_sells).then_some(self.low)
    }

    /// What a unit costs `seat` at the store now, in credits, while it has stock.
    ///
    /// # Panics
    ///
    /// Panics for a seat the game does not have.
    #[must_use]
    pub fn store_charges(&self, seat: SeatId) -> Option<i32> {
        let price = credits(self.store_ask()?);
        Some(self.trader(seat).favoured(price, Side::Buy))
    }

    /// What the store pays `seat` for a unit now, in credits, if it buys.
    ///
    /// # Panics
    ///
    /// Panics for a seat the game does not have.
    #[must_use]
    pub fn store_pays(&self, seat: SeatId) -> Option<i32> {
        let price = credits(self.store_bid()?);
        Some(self.trader(seat).favoured(price, Side::Sell))
    }

    /// What a unit at `line` costs `seat` or brings it on this side, in credits:
    /// the store's price for it where the store is who it would meet. A trader at
    /// the line comes before the store.
    ///
    /// # Panics
    ///
    /// Panics for a seat the game does not have.
    #[must_use]
    pub fn price_at(&self, seat: SeatId, side: Side, line: i32) -> i32 {
        let (store, price, is_first) = match side {
            Side::Buy => (
                self.store_ask(),
                self.store_charges(seat),
                self.best_ask().is_none_or(|ask| ask > line),
            ),
            Side::Sell => (
                self.store_bid(),
                self.store_pays(seat),
                self.best_bid().is_none_or(|bid| bid < line),
            ),
        };
        let is_store_s = store == Some(line) && is_first;
        price
            .filter(|_| is_store_s)
            .unwrap_or_else(|| credits(line))
    }

    /// Whose bid is the highest in whole credits, and what it is. Of equals it
    /// is the one with the lowest standing.
    #[must_use]
    pub fn leader(&self) -> Option<(SeatId, i32)> {
        let highest = credits(self.best_bid()?);
        let is_there = |(_, line): &(SeatId, i32)| credits(*line) == highest;
        let there = self.offers(Side::Buy).filter(is_there);
        Some((self.poorest(there.map(|(seat, _)| seat))?, highest))
    }

    /// How far a walking trader's line moves in a tick, in 1/256 of a credit.
    /// The view keeps its height as it climbs, and with it the pace.
    #[must_use]
    pub fn pace(&self, rules: &MarketRules) -> i32 {
        (self.high - self.low) / i32::from(rules.crossing_ticks.get())
    }

    /// The trader in `seat`.
    ///
    /// # Panics
    ///
    /// Panics for a seat the game does not have.
    #[must_use]
    pub const fn trader(&self, seat: SeatId) -> &Trader {
        &self.traders[seat.0 as usize]
    }

    /// Lets each trader pick a side by walking towards it. Nobody sells
    /// without stock.
    fn declare(&mut self, climbs: [i32; SEATS]) {
        for (seat, climb) in climbs.into_iter().enumerate() {
            let side = match climb {
                1 if self.traders[seat].stock > 0 => Side::Sell,
                -1 => Side::Buy,
                _ => continue,
            };
            self.traders[seat].side = side;
            self.traders[seat].line = self.outside(side);
        }
    }

    /// Where a trader on `side` waits without an offer, in 1/256 of a credit.
    #[must_use]
    pub const fn outside(&self, side: Side) -> i32 {
        match side {
            Side::Buy => self.low - CREDIT,
            Side::Sell => self.high + CREDIT,
        }
    }
}

impl Trader {
    /// What the store makes of a `price` in credits for this trader, to the nearest.
    const fn favoured(&self, price: i32, side: Side) -> i32 {
        let share = match side {
            Side::Buy => 100 - self.favour as i32,
            Side::Sell => 100 + self.favour as i32,
        };
        (price * share + 50) / 100
    }

    /// A trader with money and nothing to sell.
    const fn buyer(seat: SeatId, colony: &Colony) -> Self {
        let holding = colony.holding(seat);
        Self {
            credits: holding.credits,
            stock: 0,
            need: 0,
            standing: holding.standing,
            side: Side::Buy,
            line: 0,
            sold_to_store: 0,
            favour: 0,
        }
    }
}

/// A line's price in whole credits, to the nearest.
#[must_use]
pub const fn credits(line: i32) -> i32 {
    (line + CREDIT / 2).div_euclid(CREDIT)
}
