//! One tick of an auction: lines move and stop at each other, and whoever
//! stands level trades.

use super::{CREDIT, Lot, Market, Meeting, Side, credits};
use crate::sim::event::Event;
use crate::sim::rules::MarketRules;
use crate::sim::{SEATS, SeatId};

impl Market {
    /// Moves every line and trades what is due. Returns whether anything
    /// moved or anyone stands level.
    pub(super) fn trade(
        &mut self,
        climbs: [i32; SEATS],
        rules: &MarketRules,
        events: &mut Vec<Event>,
    ) -> bool {
        let before = self.traders.map(|trader| trader.line);
        let (bid, ask) = (self.best_bid(), self.best_ask());
        self.move_lines(climbs, rules);
        self.part_crossed(before);
        self.follow_bids(rules);
        self.announce(bid, ask, events);
        self.deal(rules, events);
        self.meeting.is_some() || before != self.traders.map(|trader| trader.line)
    }

    /// The highest price a trader bids, if any does.
    #[must_use]
    pub fn best_bid(&self) -> Option<i32> {
        self.offers(Side::Buy).map(|(_, line)| line).max()
    }

    /// The lowest price a trader asks, if any does.
    #[must_use]
    pub fn best_ask(&self) -> Option<i32> {
        self.offers(Side::Sell).map(|(_, line)| line).min()
    }

    /// Every trader with an offer on this side, and its price.
    pub(super) fn offers(&self, side: Side) -> impl Iterator<Item = (SeatId, i32)> {
        SeatId::ALL
            .into_iter()
            .filter(move |seat| self.trader(*seat).side == side)
            .filter_map(|seat| Some((seat, self.offer(seat)?)))
    }

    /// Walks each line its way, within what its trader can pay or has to
    /// sell.
    fn move_lines(&mut self, climbs: [i32; SEATS], rules: &MarketRules) {
        let dearest = match self.lot {
            Lot::Good(good) => i32::from(rules.good(good).dearest) * CREDIT,
            // Only a purse limits a bid for land.
            Lot::Plot(_) => i32::MAX,
        };
        let highest_bid = self.store_ask().unwrap_or(dearest.max(self.store_sells));
        let pace = self.pace(rules);
        let (buyers, sellers) = (self.outside(Side::Buy), self.outside(Side::Sell));
        let low = self.low;
        for (trader, climb) in self.traders.iter_mut().zip(climbs) {
            let line = trader.line + climb * pace;
            trader.line = match trader.side {
                Side::Buy => line
                    .min(trader.credits * CREDIT)
                    .min(highest_bid)
                    .max(buyers),
                Side::Sell if trader.stock == 0 => sellers,
                Side::Sell => line.clamp(low, sellers),
            };
        }
    }

    /// Stops lines that passed each other where they met: at the one that
    /// stood still, or halfway between two that moved.
    fn part_crossed(&mut self, before: [i32; SEATS]) {
        let (Some(bid), Some(ask)) = (self.best_bid(), self.best_ask()) else {
            return;
        };
        if bid <= ask {
            return;
        }
        let was = |side| {
            self.traders
                .iter()
                .zip(before)
                .filter(move |(trader, _)| trader.side == side)
                .map(|(_, line)| line)
        };
        let bid_was = was(Side::Buy).max().unwrap_or(bid);
        let ask_was = was(Side::Sell).min().unwrap_or(ask);
        let met = i32::midpoint(bid_was, ask_was).clamp(ask, bid);
        for trader in &mut self.traders {
            trader.line = match trader.side {
                Side::Buy => trader.line.min(met),
                Side::Sell => trader.line.max(met),
            };
        }
    }

    /// Moves the view up with a bid past its top, and everyone waiting
    /// outside it along. In the sale of a plot it comes down again with the
    /// bid, so a bluff doesn't leave the plot too dear for everyone.
    fn follow_bids(&mut self, rules: &MarketRules) {
        let lowest_top = match self.lot {
            Lot::Good(_) => self.high,
            Lot::Plot(_) => (self.price + i32::from(rules.sale.span)) * CREDIT,
        };
        let top = self.best_bid().unwrap_or(lowest_top).max(lowest_top);
        if top == self.high {
            return;
        }
        let was_outside = SeatId::ALL.map(|seat| self.offer(seat).is_none());
        (self.low, self.high) = (self.low + top - self.high, top);
        for (seat, was_outside) in SeatId::ALL.into_iter().zip(was_outside) {
            if was_outside || self.offer(seat).is_none() {
                let outside = self.outside(self.trader(seat).side);
                self.traders[usize::from(seat.0)].line = outside;
            }
        }
    }

    /// Whether the best bid for a plot just rose enough that the others get
    /// time to answer it. A smaller raise wins as well, but buys no time, or
    /// creeping up would keep a sale open.
    pub(super) fn has_raise(&mut self, rules: &MarketRules) -> bool {
        let (Lot::Plot(_), Some(bid)) = (self.lot, self.best_bid()) else {
            return false;
        };
        let raise = i32::from(rules.sale.least_raise) * CREDIT;
        let is_raise = self.answered.is_none_or(|before| bid >= before + raise);
        if is_raise {
            self.answered = Some(bid);
        }
        is_raise
    }

    /// Says when the best bid rose or the best ask fell by a credit.
    fn announce(&self, bid: Option<i32>, ask: Option<i32>, events: &mut Vec<Event>) {
        if let Some(now) = self.best_bid().map(credits)
            && bid.is_none_or(|bid| now > credits(bid))
        {
            events.push(Event::Bid(now));
        }
        if let Some(now) = self.best_ask().map(credits)
            && ask.is_none_or(|ask| now < credits(ask))
        {
            events.push(Event::Ask(now));
        }
    }

    /// The trader with the lowest standing among `seats`, the game's lower
    /// seat of equals.
    pub(super) fn poorest(&self, seats: impl Iterator<Item = SeatId>) -> Option<SeatId> {
        seats.min_by_key(|seat| {
            let place = seat.counted_from(self.first).0;
            (self.trader(*seat).standing, place)
        })
    }

    /// Who stands level, as buyer and seller, and at what price.
    fn level(&self, rules: &MarketRules) -> Option<(Option<SeatId>, Option<SeatId>, i32)> {
        let (bid, ask) = (self.best_bid(), self.best_ask());
        let buyer = |line| {
            let there = self.offers(Side::Buy).filter(move |(_, at)| *at == line);
            self.poorest(there.map(|(seat, _)| seat))
        };
        let seller = |line, to_store: bool| {
            let there = self
                .offers(Side::Sell)
                .filter(move |(_, at)| *at == line)
                .filter(move |(seat, _)| !to_store || self.store_takes(*seat, rules));
            self.poorest(there.map(|(seat, _)| seat))
        };
        match (bid, ask) {
            (Some(bid), Some(ask)) if bid == ask => Some((buyer(bid), seller(ask, false), bid)),
            (Some(bid), _) if self.store_ask() == Some(bid) => Some((buyer(bid), None, bid)),
            (_, Some(ask)) if self.store_bid() == Some(ask) => {
                seller(ask, true).map(|seller| (None, Some(seller), ask))
            }
            _ => None,
        }
    }

    /// Keeps the meeting going while the same two stand level, and hands over
    /// a unit each time one is due.
    fn deal(&mut self, rules: &MarketRules, events: &mut Vec<Event>) {
        let Some((buyer, seller, line)) = self.level(rules) else {
            self.meeting = None;
            return;
        };
        let mut meeting = match self.meeting {
            Some(meeting) if (meeting.buyer, meeting.seller) == (buyer, seller) => meeting,
            _ => Meeting {
                buyer,
                seller,
                units: 0,
                wait: rules.trade_ticks,
            },
        };
        meeting.wait = meeting.wait.saturating_sub(1);
        if meeting.wait == 0 {
            meeting.units = meeting.units.saturating_add(1);
            meeting.wait = if meeting.units < rules.quick_after {
                rules.trade_ticks
            } else {
                rules.quick_trade_ticks
            };
            self.hand_over(buyer, seller, credits(line), events);
        }
        self.meeting = Some(meeting);
    }

    /// Moves one unit and its price between two parties. The store's is what it
    /// makes of it for the other one. What goes off the world is gone.
    fn hand_over(
        &mut self,
        buyer: Option<SeatId>,
        seller: Option<SeatId>,
        price: i32,
        events: &mut Vec<Event>,
    ) {
        let price = match (buyer, seller) {
            (Some(seat), None) => self.trader(seat).favoured(price, Side::Buy),
            (None, Some(seat)) => self.trader(seat).favoured(price, Side::Sell),
            _ => price,
        };
        events.push(Event::Traded {
            buyer,
            seller,
            price,
        });
        if let Some(SeatId(seat)) = buyer {
            let trader = &mut self.traders[usize::from(seat)];
            trader.credits -= price;
            trader.stock += 1;
        } else if !self.is_off_world {
            self.store += 1;
        }
        if let Some(SeatId(seat)) = seller {
            let trader = &mut self.traders[usize::from(seat)];
            trader.credits += price;
            trader.stock -= 1;
            trader.sold_to_store += i32::from(buyer.is_none());
        } else {
            self.store -= 1;
            if self.store == 0 {
                events.push(Event::SoldOut);
            }
        }
    }
}
