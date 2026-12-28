//! Doing: a behaviour tree for each choice, and the steps trees are made of.

use bonsai_bt::Behavior::{self, Action, Sequence, WaitForever, While};
use bonsai_bt::{BT, Status};

use super::worth::{Choice, Sight};
use crate::sim::{CREDIT, Market, MarketRules, Rules, SeatId, Side, Stage};

/// One step of a tree. Those that walk go towards a deal on the bot's side:
/// up for a buyer, down for a seller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::bots) enum Act {
    /// Walk to the choice's side until the auction opens.
    Declare(Side),
    /// Walk until this close to the best offer, or as far as a unit is worth.
    Approach(i32),
    /// Better the offer by a credit, if a unit is worth that.
    Offer,
    /// Walk until this far above the best rival, or out of the market when a
    /// plot is not worth that.
    Outbid(i32),
    /// Stand level while units change hands at a price they are worth.
    Hold,
    /// Stay put for this many ticks.
    Linger(u16),
    /// Walk this far away from a deal.
    BackOff(i32),
    /// Walk out of the market.
    Leave,
}

/// What a tree remembers between ticks.
#[derive(Debug, Clone, Default)]
pub(in crate::bots) struct Board {
    /// Which way this tick's step climbs, once one has taken the tick.
    pub climb: Option<i32>,
    /// Ticks spent lingering.
    lingered: u16,
    /// Where the line was when the step began.
    from: Option<i32>,
}

/// The tree that carries out `choice`, waiting `patience` ticks between
/// offers.
///
/// Every loop has a `Linger`, which always takes a tick. Without one a loop
/// whose steps were all done would run for ever in one tick.
pub(in crate::bots) fn tree(choice: Choice, patience: u16, rules: &Rules) -> BT<Act, Board> {
    let credits = |credits: u16| i32::from(credits) * CREDIT;
    let (rules, raise) = (&rules.bots, rules.market.sale.least_raise);
    let steps = match choice {
        Choice::Fill | Choice::Hoard | Choice::Sell => vec![
            Action(Act::Approach(credits(rules.haggle))),
            Action(Act::Linger(patience)),
            Action(Act::Offer),
            Action(Act::Hold),
        ],
        Choice::Provoke => vec![
            Action(Act::Approach(credits(rules.tease))),
            Action(Act::Linger(patience)),
            Action(Act::BackOff(credits(rules.retreat))),
            Action(Act::Linger(patience)),
        ],
        Choice::Land => vec![
            Action(Act::Linger(patience)),
            Action(Act::Outbid(credits(raise))),
        ],
        Choice::Rest => vec![Action(Act::Leave), Action(Act::Linger(patience))],
    };
    let for_good: Behavior<Act> = While(Box::new(WaitForever), steps);
    let tree = match choice.side() {
        Some(side) => Sequence(vec![Action(Act::Declare(side)), for_good]),
        None => for_good,
    };
    BT::new(tree, Board::default())
}

/// The market as a step needs it: the bot's own place in it as it is now, and
/// the rest as the bot last saw it.
#[derive(Debug, Clone, Copy)]
pub(in crate::bots) struct Scene {
    is_declaring: bool,
    /// 1 when a deal is up from here, -1 when it is down.
    towards: i32,
    /// Its line, and the prices below, counted so that a deal is always
    /// towards the larger number.
    line: i32,
    /// The best offer to meet.
    best: i32,
    /// The best rival's bid for a plot, if there is one.
    rival: Option<i32>,
    /// As far as it would go.
    worth: i32,
    /// Outside the market, with no offer.
    outside: i32,
    /// As near to a price as walking gets.
    slack: i32,
    is_trading: bool,
}

impl Scene {
    pub fn new(market: &Market, seat: SeatId, sight: Sight, rules: &MarketRules) -> Self {
        let trader = market.trader(seat);
        let (towards, best, worth) = match trader.side {
            Side::Buy => (1, sight.best_ask.unwrap_or(market.high), sight.buy_up_to),
            Side::Sell => (-1, sight.best_bid.unwrap_or(market.low), sight.sell_down_to),
        };
        let is_mine = |party: Option<SeatId>| party == Some(seat);
        Self {
            is_declaring: matches!(market.stage, Stage::Declare(_)),
            towards,
            line: trader.line * towards,
            best: best * towards,
            rival: sight.rival,
            worth: worth * towards,
            outside: market.outside(trader.side) * towards,
            slack: market.pace(rules),
            is_trading: market
                .meeting
                .is_some_and(|it| is_mine(it.buyer) || is_mine(it.seller)),
        }
    }

    /// Takes a step: whether it is done or still going. One step at most
    /// takes the tick, and those after it wait for the next.
    pub fn perform(&self, act: Act, board: &mut Board) -> Status {
        if board.climb.is_some() {
            return Status::Running;
        }
        let climb = match act {
            Act::Declare(side) => self.is_declaring.then_some(match side {
                Side::Buy => -1,
                Side::Sell => 1,
            }),
            Act::Approach(short) => self.walk_to((self.best - short).min(self.worth)),
            Act::Offer => self.offer(board),
            Act::Outbid(raise) => self.outbid(raise),
            Act::Hold => self.is_trading.then(|| self.give_way().unwrap_or_default()),
            Act::Linger(ticks) => {
                board.lingered += 1;
                let is_waiting = board.lingered <= ticks;
                if !is_waiting {
                    board.lingered = 0;
                }
                is_waiting.then(|| self.give_way().unwrap_or_default())
            }
            Act::BackOff(far) => {
                let from = *board.from.get_or_insert(self.line);
                let target = (from - far).max(self.outside);
                (self.line > target + self.slack).then_some(-self.towards)
            }
            Act::Leave => (self.line > self.outside).then_some(-self.towards),
        };
        board.climb = climb;
        if climb.is_some() {
            return Status::Running;
        }
        board.from = None;
        Status::Success
    }

    /// Towards `target` if the line is short of it, and back if a unit is no
    /// longer worth the line's price.
    fn walk_to(&self, target: i32) -> Option<i32> {
        if self.line + self.slack < target {
            return Some(self.towards);
        }
        self.give_way()
    }

    /// Away from a price a unit is not worth.
    fn give_way(&self) -> Option<i32> {
        (self.line > self.worth + self.slack && self.line > self.outside).then_some(-self.towards)
    }

    /// Towards a bid that beats the rival's by `raise`, or just inside when
    /// there is none. One the plot is not worth sends it out, unless it leads.
    fn outbid(&self, raise: i32) -> Option<i32> {
        let opening = self.outside + CREDIT + self.slack;
        let target = self.rival.map_or(opening, |rival| rival + raise);
        let is_behind = self.rival.is_some_and(|rival| rival >= self.line);
        if target <= self.worth {
            self.walk_to(target)
        } else if is_behind {
            (self.line > self.outside).then_some(-self.towards)
        } else {
            self.give_way()
        }
    }

    fn offer(&self, board: &mut Board) -> Option<i32> {
        let from = *board.from.get_or_insert(self.line);
        if self.is_trading {
            return None;
        }
        self.walk_to((from + CREDIT.max(2 * self.slack)).min(self.worth))
    }
}
