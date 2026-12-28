//! The market's tests: opening, prices, the lines, the store and the clock.

mod sale;

use super::super::dice::Dice;
use super::super::{Cat, Rules, SeatId, Terrain, Worker, World, WorldId};
use super::*;

const YOU: SeatId = SeatId(0);

fn rules() -> MarketRules {
    Rules::standard().market
}

/// A good's auction in this colony as it opens.
fn opened(good: Good, colony: &Colony) -> Market {
    Market::open(good, colony, &Rules::standard())
}

fn colony() -> Colony {
    let world = World::of(WorldId::Temperate);
    let plots = world.lay_out(&mut Dice::new(7, 3));
    Colony::new((&world, plots), [Cat::default(); SEATS], &Rules::standard())
}

/// A Rations auction past its declaring stage at a price of 30 (18 to 42),
/// where the traders have these sides, stocks and credits.
fn open(traders: [(Side, i32, i32); SEATS]) -> Market {
    let mut market = opened(Good::Rations, &colony());
    market.stage = Stage::Auction(rules().auction_ticks);
    for (seat, (side, stock, credits)) in traders.into_iter().enumerate() {
        let line = market.outside(side);
        let trader = &mut market.traders[seat];
        (trader.side, trader.stock, trader.credits) = (side, stock, credits);
        (trader.line, trader.standing) = (line, credits + stock * 30);
    }
    market
}

const IDLE: (Side, i32, i32) = (Side::Buy, 4, 500);

/// Runs `ticks` with everyone walking the same way throughout.
fn run(market: &mut Market, climbs: [i32; SEATS], ticks: u32) -> Vec<Event> {
    let mut events = Vec::new();
    for _ in 0..ticks {
        market.step(climbs, &rules(), &mut events);
    }
    events
}

fn trades(events: &[Event]) -> Vec<(Option<SeatId>, Option<SeatId>, i32)> {
    let trade = |event: &Event| match *event {
        Event::Traded {
            buyer,
            seller,
            price,
        } => Some((buyer, seller, price)),
        _ => None,
    };
    events.iter().filter_map(trade).collect()
}

#[test]
fn an_auction_opens_at_the_price_with_everyone_on_their_side() {
    let mut colony = colony();
    colony.prices[0] = 50;
    for (holding, stock) in colony.holdings.iter_mut().zip([0, 1, 2, 9]) {
        holding.stock[0] = stock;
    }
    let market = opened(Good::Rations, &colony);
    assert_eq!((credits(market.low), credits(market.high)), (30, 70));
    assert_eq!(market.stage, Stage::Declare(rules().declare_ticks));
    let sides = market.traders.map(|trader| trader.side);
    assert_eq!(sides, [Side::Buy, Side::Buy, Side::Sell, Side::Sell]);
    for trader in &market.traders {
        assert_eq!(trader.line, market.outside(trader.side));
        assert_eq!(trader.need, 1, "the cat's own");
    }
}

#[test]
fn a_price_follows_demand_over_supply_between_its_cheapest_and_dearest() {
    let mut colony = colony();
    let mut price = |good: Good, last, stock, store| {
        (colony.prices[good as usize], colony.store[good as usize]) = (last, store);
        for holding in &mut colony.holdings {
            holding.stock[good as usize] = stock;
        }
        next_price(good, &colony, &Rules::standard(), &mut Dice::new(7, 4))
    };
    // Four cats and 3 to spare make a demand of 7.
    assert_eq!(price(Good::Rations, 30, 1, 3), 30);
    assert_eq!(price(Good::Rations, 30, 0, 3), 50, "(30 + 30 * 7 / 3) / 2");
    assert_eq!(price(Good::Rations, 15, 50, 0), 15, "the cheapest");
    assert_eq!(price(Good::Rations, 120, 0, 0), 120, "the dearest");
    assert_eq!(price(Good::Power, 25, 0, 3), 25);
    assert_eq!(price(Good::Alloy, 40, 0, 15), 40, "a demand of 15");
    assert_eq!(price(Good::Alloy, 40, 0, 5), 80);
}

#[test]
fn demand_grows_with_the_humans_at_work() {
    let mut colony = colony();
    for (terrain, job) in [
        (Terrain::Flat, Good::Power),
        (Terrain::Hills, Good::Alloy),
        (Terrain::Fertile, Good::Rations),
    ] {
        let is_one = |plot: &&mut super::super::Plot| plot.terrain == Some(terrain);
        let plot = colony.plots.iter_mut().find(is_one).unwrap();
        (plot.owner, plot.human) = (Some(YOU), Some(Worker::new(job)));
    }
    let needs = Good::ALL.map(|good| colony.demand(YOU, good, &Rules::standard()));
    assert_eq!(
        needs,
        [4, 2, 3, 0],
        "Power makes its own, and one of them is next for The Vet"
    );
    let rules = Rules::standard().production;
    assert_eq!(
        colony.need(YOU, Good::Alloy, &rules),
        0,
        "upkeep takes none"
    );
    for holding in &mut colony.holdings {
        holding.stock = [0; 4];
    }
    colony.store = [5; 4];
    // 7 needed, 3 to spare, 5 to be had.
    let price = next_price(
        Good::Rations,
        &colony,
        &Rules::standard(),
        &mut Dice::new(7, 4),
    );
    assert_eq!(price, i32::midpoint(30, 30 * 10 / 5));
}

#[test]
fn nepeta_goes_its_own_way_within_its_bounds() {
    let mut colony = colony();
    let mut dice = Dice::new(7, 4);
    let mut moves = Vec::new();
    for _ in 0..500 {
        let last = colony.prices[3];
        let price = next_price(Good::Nepeta, &colony, &Rules::standard(), &mut dice);
        assert!((30..=140).contains(&price));
        moves.push(price - last);
        colony.prices[3] = price;
    }
    assert_eq!(moves.iter().min(), Some(&-25));
    assert_eq!(moves.iter().max(), Some(&25));
}

#[test]
fn an_off_world_buyer_takes_any_number_and_keeps_them() {
    let mut colony = colony();
    colony.holding_mut(YOU).stock[3] = 9;
    colony.holding_mut(YOU).credits = 0;
    assert!(Market::has_any(Good::Nepeta, &colony));
    let mut market = opened(Good::Nepeta, &colony);
    market.stage = Stage::Auction(400);
    assert_eq!(credits(market.low), 56, "80% of 70");
    assert_eq!(market.store_ask(), None, "there is none to be had");
    let events = run(&mut market, [-1, 0, 0, 0], 200);
    assert_eq!(trades(&events), [(None, Some(YOU), 56); 9]);
    assert_eq!(market.store, 0);
    market.settle(&mut colony, &mut Vec::new());
    let holding = colony.holding(YOU);
    assert_eq!((holding.credits, holding.stock[3]), (9 * 56, 0));
    assert!(!Market::has_any(Good::Nepeta, &colony));
}

#[test]
fn what_changes_hands_is_written_down_for_that_good_alone() {
    let mut colony = colony();
    let mut market = open([(Side::Buy, 0, 500), IDLE, IDLE, IDLE]);
    run(&mut market, [1, 0, 0, 0], 80);
    let bought = market.traders[0].stock;
    assert!(bought > 0);
    market.settle(&mut colony, &mut Vec::new());
    let holding = colony.holding(YOU);
    assert_eq!(holding.stock, [bought, 3, 0, 0]);
    assert_eq!(holding.credits, 500 - 42 * bought);
    assert_eq!(colony.store, [12 - bought, 12, 12, 0]);
}

#[test]
fn a_side_is_chosen_by_walking_to_it_and_only_stock_can_be_sold() {
    let mut market = opened(Good::Rations, &colony());
    (market.traders[2].stock, market.traders[2].side) = (0, Side::Buy);
    run(&mut market, [1, -1, 1, 0], 1);
    let [first, second, third, _] = market.traders;
    assert_eq!((first.side, second.side), (Side::Sell, Side::Buy));
    assert_eq!(third.side, Side::Buy, "nothing to sell");
    assert_eq!(first.line, market.high + CREDIT);
    assert_eq!(second.line, market.low - CREDIT);
    let left = u32::from(rules().declare_ticks) - 1;
    run(&mut market, [0; SEATS], left);
    assert_eq!(market.stage, Stage::Auction(rules().auction_ticks));
}

#[test]
fn a_line_crosses_from_one_store_price_to_the_other_in_its_time() {
    let mut market = open([IDLE; SEATS]);
    market.store = 0;
    let crossing = u32::from(rules().crossing_ticks.get());
    run(&mut market, [1, 0, 0, 0], crossing);
    let short_of_top = market.high - market.traders[0].line;
    assert!(
        (0..=2 * CREDIT).contains(&short_of_top),
        "{short_of_top} short"
    );
}

#[test]
fn a_bid_stops_at_the_ask_and_trades_there() {
    let mut market = open([IDLE, (Side::Sell, 9, 100), IDLE, IDLE]);
    run(&mut market, [0, -1, 0, 0], 30);
    let ask = market.traders[1].line;
    let events = run(&mut market, [1, 0, 0, 0], 50);
    assert_eq!(market.traders[0].line, ask, "held at the ask");
    assert_eq!(market.traders[1].line, ask, "the ask did not give way");
    let trades = trades(&events);
    let expected = (Some(YOU), Some(SeatId(1)), credits(ask));
    assert!(trades.iter().all(|trade| *trade == expected));
    let units = trades.len() as i32;
    assert!(units > 0);
    let [buyer, seller, ..] = market.traders;
    assert_eq!((buyer.stock, seller.stock), (4 + units, 9 - units));
    assert_eq!(buyer.credits, 500 - units * credits(ask));
    assert_eq!(seller.credits, 100 + units * credits(ask));
}

#[test]
fn two_that_walk_into_each_other_meet_halfway() {
    let mut market = open([IDLE, (Side::Sell, 9, 100), IDLE, IDLE]);
    run(&mut market, [1, -1, 0, 0], 40);
    let [buyer, seller, ..] = market.traders;
    assert_eq!(buyer.line, seller.line);
    assert!((buyer.line - 30 * CREDIT).abs() <= CREDIT, "{}", buyer.line);
}

#[test]
fn a_deal_takes_half_a_second_a_unit_and_speeds_up_after_four() {
    let mut market = open([(Side::Buy, 0, 5000), IDLE, IDLE, IDLE]);
    let mut when = Vec::new();
    let mut tick = 0;
    while when.len() < 7 {
        tick += 1;
        if !trades(&run(&mut market, [1, 0, 0, 0], 1)).is_empty() {
            when.push(tick);
        }
        assert!(tick < 200);
    }
    let gaps: Vec<_> = when.windows(2).map(|pair| pair[1] - pair[0]).collect();
    assert_eq!(gaps, [10, 10, 10, 5, 5, 5]);
}

#[test]
fn walking_away_ends_a_deal() {
    let mut market = open([(Side::Buy, 0, 5000), IDLE, IDLE, IDLE]);
    run(&mut market, [1, 0, 0, 0], 70);
    assert!(market.meeting.is_some());
    let store = market.store;
    run(&mut market, [-1, 0, 0, 0], 30);
    assert_eq!((market.meeting, market.store), (None, store));
}

#[test]
fn the_poorer_of_two_level_buyers_is_served_first() {
    let poor = (Side::Buy, 0, 300);
    let mut market = open([(Side::Buy, 0, 900), IDLE, poor, IDLE]);
    let events = run(&mut market, [1, 0, 1, 0], 100);
    assert_eq!(trades(&events)[0].0, Some(SeatId(2)));
}

#[test]
fn a_buyer_cannot_bid_more_than_they_hold() {
    let mut market = open([(Side::Buy, 0, 60), IDLE, IDLE, IDLE]);
    let events = run(&mut market, [1, 0, 0, 0], 100);
    assert_eq!(trades(&events), [(Some(YOU), None, 42)]);
    assert_eq!(market.traders[0].credits, 18);
    assert_eq!(market.traders[0].line, 18 * CREDIT);
}

#[test]
fn the_store_takes_only_so_many_units_from_a_trader() {
    let mut market = open([(Side::Sell, 20, 0), IDLE, IDLE, IDLE]);
    let events = run(&mut market, [-1, 0, 0, 0], 300);
    let limit = rules().store_limit;
    assert_eq!(trades(&events).len(), usize::from(limit));
    assert_eq!(market.traders[0].credits, 18 * i32::from(limit));
    assert_eq!(market.traders[0].line, market.low, "still offering");
}

#[test]
fn a_seller_with_nothing_left_steps_out() {
    let mut market = open([(Side::Sell, 2, 0), IDLE, IDLE, IDLE]);
    let events = run(&mut market, [-1, 0, 0, 0], 120);
    assert_eq!(trades(&events).len(), 2);
    assert_eq!(market.traders[0].line, market.high + CREDIT);
    assert_eq!(market.meeting, None);
}

#[test]
fn only_a_better_bid_or_ask_is_announced() {
    let mut market = open([(Side::Buy, 4, 25), (Side::Sell, 9, 0), IDLE, IDLE]);
    let events = run(&mut market, [1, 0, 0, 0], 60);
    assert_eq!(events, (18..=25).map(Event::Bid).collect::<Vec<_>>());
    assert_eq!(run(&mut market, [-1, 0, 0, 0], 5), []);
    let events = run(&mut market, [0, -1, 0, 0], 20);
    assert_eq!(events.first(), Some(&Event::Ask(42)));
    assert!(events.is_sorted_by_key(|event| match event {
        Event::Ask(price) => -price,
        _ => panic!("{event:?}"),
    }));
    assert_eq!(run(&mut market, [0, 1, 0, 0], 5), []);
}

#[test]
fn past_a_sold_out_store_the_view_climbs_with_the_bid_to_the_ceiling() {
    let mut market = open([
        (Side::Buy, 0, 5000),
        (Side::Sell, 3, 0),
        (Side::Buy, 4, 50),
        IDLE,
    ]);
    market.store = 1;
    let events = run(&mut market, [1, 0, 0, 0], 80);
    assert!(events.contains(&Event::SoldOut));
    assert_eq!(market.store, 0, "nothing more to sell");
    assert!(market.high > 42 * CREDIT, "climbed past the red line");
    assert_eq!(market.traders[0].line, market.high);
    assert_eq!(market.high - market.low, 24 * CREDIT, "same height");
    assert_eq!(market.traders[1].line, market.high + CREDIT, "rode up");
    assert_eq!(market.traders[2].line, market.low - CREDIT, "rode up");
    run(&mut market, [1, 0, 0, 0], 190);
    assert_eq!(credits(market.high), 120, "four times the base price");
    run(&mut market, [-1, 0, 0, 0], 10);
    assert_eq!(credits(market.high), 120, "it stays up");
    let store = market.store;
    run(&mut market, [-1, -1, 0, 0], 80);
    assert_eq!(market.traders[1].line, market.low);
    assert_eq!(market.store, store, "the store pays no more than its price");
}

#[test]
fn the_clock_runs_faster_while_nobody_moves() {
    let start = rules().auction_ticks;
    let mut still = open([IDLE; SEATS]);
    run(&mut still, [0; SEATS], 10);
    assert_eq!(still.stage, Stage::Auction(start - 30));
    let mut busy = open([IDLE; SEATS]);
    run(&mut busy, [1, 0, 0, 0], 10);
    assert_eq!(busy.stage, Stage::Auction(start - 10));
}

#[test]
fn the_last_seconds_are_counted_once_each_and_then_it_closes() {
    let mut market = open([IDLE; SEATS]);
    let ticks = u32::from(rules().auction_ticks).div_ceil(3);
    let events = run(&mut market, [0; SEATS], ticks);
    let counted: Vec<_> = events
        .iter()
        .filter(|event| matches!(event, Event::Countdown(_)))
        .collect();
    assert_eq!(counted, [5, 4, 3, 2, 1].map(Event::Countdown).each_ref());
    assert_eq!(events.last(), Some(&Event::AuctionClosed));
    assert_eq!(market.left(), 0);
}

#[test]
fn a_deal_still_open_at_the_close_is_over() {
    let mut market = open([(Side::Buy, 0, 5000), IDLE, IDLE, IDLE]);
    market.stage = Stage::Auction(60);
    run(&mut market, [1, 0, 0, 0], 59);
    assert!(market.meeting.is_some());
    run(&mut market, [1, 0, 0, 0], 1);
    assert_eq!((market.meeting, market.left()), (None, 0));
}

#[test]
fn alloy_is_needed_for_a_human_not_upgraded_while_turns_are_left() {
    let rules = Rules::standard();
    let mut colony = colony();
    colony.round = rules.rounds;
    let is_land = |plot: &&mut super::super::Plot| plot.terrain.is_some();
    let mut plots = colony.plots.iter_mut().filter(is_land);
    let (one, other) = (plots.next().unwrap(), plots.next().unwrap());
    for plot in [&mut *one, &mut *other] {
        (plot.owner, plot.human) = (Some(YOU), Some(Worker::new(Good::Power)));
    }
    one.human = Some(Worker {
        upgrades: 1,
        ..Worker::new(Good::Power)
    });
    let need = |colony: &Colony| colony.demands(Good::Alloy, &rules);
    assert_eq!(need(&colony), 0, "no turn is left");
    colony.round -= 1;
    assert_eq!(need(&colony), 3, "the cheapest visit of the two");
    for (upgrades, takes) in [(1, 5), (2, 7), (3, 0)] {
        for human in colony.humans_mut() {
            human.upgrades = upgrades;
        }
        assert_eq!(need(&colony), takes);
    }
}

#[test]
fn a_diplomat_has_a_better_price_at_the_store_and_only_there() {
    let deal = |favour, traders, climbs| {
        let mut market = open(traders);
        market.traders[0].favour = favour;
        let numbers = (market.store_charges(YOU), market.store_pays(YOU));
        assert_eq!(market.store_charges(SeatId(1)), Some(42));
        let had = market.trader(YOU).credits;
        let events = run(&mut market, climbs, 200);
        let price = trades(&events)[0].2;
        let first = trades(&events).len() as i32;
        let moved = (market.trader(YOU).credits - had).abs();
        assert_eq!(moved, first * price, "what is told is what is paid");
        (numbers, price)
    };
    let buyer = [(Side::Buy, 0, 500), IDLE, IDLE, IDLE];
    let seller = [(Side::Sell, 9, 500), IDLE, IDLE, IDLE];
    // 42 less a tenth is 37.8, and 18 with one more is 19.8.
    let better = (Some(38), Some(20));
    assert_eq!(deal(10, buyer, [1, 0, 0, 0]), (better, 38));
    assert_eq!(deal(10, seller, [-1, 0, 0, 0]), (better, 20));
    let usual = (Some(42), Some(18));
    assert_eq!(deal(0, buyer, [1, 0, 0, 0]), (usual, 42));
    assert_eq!(deal(0, seller, [-1, 0, 0, 0]), (usual, 18));

    // Between traders the price is where they met, whoever they are.
    let deals = |favour| {
        let mut market = open([(Side::Buy, 0, 500), (Side::Sell, 9, 500), IDLE, IDLE]);
        market.traders[0].favour = favour;
        let deals = trades(&run(&mut market, [1, -1, 0, 0], 60));
        assert_eq!((deals[0].0, deals[0].1), (Some(YOU), Some(SeatId(1))));
        deals
    };
    assert_eq!(deals(10), deals(0));
}

#[test]
fn a_line_has_the_store_s_price_only_where_the_store_would_deal() {
    let mut market = open([IDLE, (Side::Sell, 9, 500), (Side::Buy, 0, 500), IDLE]);
    market.traders[0].favour = 10;
    let at = |market: &Market, side, line| market.price_at(YOU, side, line * CREDIT);
    let all = |market: &Market| {
        [
            at(market, Side::Buy, 42),
            at(market, Side::Buy, 41),
            at(market, Side::Sell, 18),
            at(market, Side::Sell, 19),
        ]
    };
    assert_eq!(all(&market), [38, 41, 20, 19]);
    // Someone else at the line comes first.
    market.traders[1].line = 42 * CREDIT;
    market.traders[2].line = 18 * CREDIT;
    assert_eq!(all(&market), [42, 41, 18, 19]);
    market.traders[1].line = market.outside(Side::Sell);
    market.traders[2].line = market.outside(Side::Buy);
    market.store = 0;
    assert_eq!(all(&market), [42, 41, 20, 19], "none left to sell");
}
