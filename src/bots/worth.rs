//! Deciding: what one more or one fewer unit is worth to a bot right now, and
//! which choice that makes the best.

use crate::sim::{CREDIT, Good, Market, Rules, SeatId, Side, Stage, Weights};

/// What a bot can choose to do in a round.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::bots) enum Choice {
    /// Buy what it is short of.
    Fill,
    /// Buy more than it needs.
    Hoard,
    /// Sell what it can spare.
    Sell,
    /// Bid the price up and back away.
    Provoke,
    /// Outbid the others for a plot.
    Land,
    /// Make no offer.
    Rest,
}

impl Choice {
    /// Those an auction of a good has, in the order that settles ties.
    const ALL: [Self; 5] = [
        Self::Fill,
        Self::Hoard,
        Self::Sell,
        Self::Provoke,
        Self::Rest,
    ];

    /// The side it has to be on, if it needs one.
    pub const fn side(self) -> Option<Side> {
        match self {
            Self::Fill | Self::Hoard | Self::Provoke | Self::Land => Some(Side::Buy),
            Self::Sell => Some(Side::Sell),
            Self::Rest => None,
        }
    }
}

/// What a bot made of the market when it last looked. Prices are in 1/256 of
/// a credit.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(in crate::bots) struct Sight {
    /// The most it would pay for another unit.
    pub buy_up_to: i32,
    /// The least it would take for one of its own.
    pub sell_down_to: i32,
    /// The best price to buy at now, the store's included.
    pub best_ask: Option<i32>,
    /// The best price to sell at now, the store's included.
    pub best_bid: Option<i32>,
    /// The best of the others' bids for a plot.
    pub rival: Option<i32>,
    /// The side it is on, once sides are settled.
    side: Option<Side>,
    /// Units it holds beyond its need, or is short of.
    spare: i32,
    /// The market price, in percent of the base price.
    dearness: i32,
    /// How much of the clock has gone, in percent.
    gone: i32,
}

impl Sight {
    /// What a bot with these `weights` sees of a good's auction from `seat`,
    /// its prices off by its `whim` percent. It wants `ahead` units beyond its
    /// need.
    pub fn of(
        good: Good,
        (market, seat, ahead): (&Market, SeatId, i32),
        (weights, whim): (&Weights, i32),
        rules: &Rules,
    ) -> Self {
        let short_worth = rules.bots.short_worth;
        let rules = &rules.market;
        let good = rules.good(good);
        let trader = market.trader(seat);
        let spare = trader.stock - trader.need - ahead;
        let is_settled = matches!(market.stage, Stage::Auction(_));
        let side = is_settled.then_some(trader.side);
        let gone = percent_gone(market);
        // Shares of the market price, in percent.
        let between = |first: u16, last: u16| {
            let (first, last) = (i32::from(first), i32::from(last));
            first + (last - first) * gone / 100
        };
        let buy = if spare < 0 {
            between(100, short_worth)
        } else {
            i32::from(weights.spare_worth)
        };
        let sell = if spare > 0 {
            between(weights.ask_first, weights.ask_last)
        } else {
            i32::from(short_worth)
        };
        let price = |share: i32| market.price * CREDIT * share / 100 * whim / 100;
        let store_bid = market.store_bid();
        let store_bid = store_bid.filter(|_| market.store_takes(seat, rules));
        let (buy_up_to, sell_down_to) =
            to_store((market, seat), store_bid, (price(buy), price(sell)));
        Self {
            buy_up_to,
            sell_down_to,
            best_ask: lowest(market.best_ask(), market.store_ask()),
            best_bid: market.best_bid().max(store_bid),
            rival: None,
            side,
            spare,
            dearness: market.price * 100 / i32::from(good.base).max(1),
            gone,
        }
    }

    /// What it sees of a plot's sale, where the plot is worth this many credits
    /// to it. Until half the time is gone it may act as if it were more.
    pub fn of_land(market: &Market, seat: SeatId, worth: i32, weights: &Weights) -> Self {
        let overbid = if percent_gone(market) < 50 {
            weights.overbid
        } else {
            0
        };
        let others = SeatId::ALL.into_iter().filter(|other| *other != seat);
        Self {
            buy_up_to: worth * (100 + i32::from(overbid)) / 100 * CREDIT,
            rival: others.filter_map(|other| market.offer(other)).max(),
            ..Self::default()
        }
    }

    /// The most appealing choice open to it, the first of equals.
    pub fn choose(&self, weights: &Weights) -> Choice {
        let is_open = |choice: &Choice| match (self.side, choice.side()) {
            (Some(on), Some(needs)) => on == needs,
            _ => true,
        };
        // `max_by_key` keeps the last of equals, so look from the end.
        Choice::ALL
            .into_iter()
            .rev()
            .filter(is_open)
            .max_by_key(|choice| self.appeal(*choice, weights))
            .unwrap_or(Choice::Rest)
    }

    /// How much a choice appeals. Resting always does, a little.
    fn appeal(&self, choice: Choice, weights: &Weights) -> i32 {
        match choice {
            Choice::Fill if self.spare < 0 && self.gone >= weights.fill_after.into() => 1000,
            Choice::Hoard => {
                let has_use = (0..i32::from(weights.hoard_units)).contains(&self.spare);
                let cheap = (200 - self.dearness).max(0);
                i32::from(has_use) * i32::from(weights.hoard) * cheap / 100
            }
            Choice::Sell => i32::from(weights.sell) * self.spare.max(0) * self.dearness / 100,
            Choice::Provoke => weights.provoke.into(),
            Choice::Rest => 1,
            Choice::Fill | Choice::Land => 0,
        }
    }
}

/// The most to pay and the least to take, taken as far as the store's lines where
/// what a unit comes to there is within them. Its price may be better than its
/// line says.
fn to_store(
    (market, seat): (&Market, SeatId),
    store_bid: Option<i32>,
    (most, least): (i32, i32),
) -> (i32, i32) {
    let price = |side, line| market.price_at(seat, side, line) * CREDIT;
    let ask = market.store_ask();
    let ask = ask.filter(|line| price(Side::Buy, *line) <= most);
    let bid = store_bid.filter(|line| price(Side::Sell, *line) >= least);
    (
        most.max(ask.unwrap_or(most)),
        least.min(bid.unwrap_or(least)),
    )
}

/// How much of an auction's clock has gone, in percent: none while sides are
/// chosen.
const fn percent_gone(market: &Market) -> i32 {
    match (market.stage, market.stage_ticks as i32) {
        (Stage::Declare(_), _) => 0,
        (Stage::Auction(_), 0) => 100,
        (Stage::Auction(left), all) => (all - left as i32) * 100 / all,
    }
}

/// The lower of two prices, either of which may be missing.
fn lowest(one: Option<i32>, other: Option<i32>) -> Option<i32> {
    one.into_iter().chain(other).min()
}
