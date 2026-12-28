//! The sale of a plot: who wins it, what they pay, and how long it stays open.

use super::*;

const UP: i32 = 1;

/// A sale past its first look at the plot, with everyone waiting outside.
/// Standings fall from the first seat to the last, so the last wins a tie.
fn sale(credits: [i32; SEATS]) -> (Market, Colony) {
    let mut colony = colony();
    for (seat, (holding, credits)) in colony.holdings.iter_mut().zip(credits).enumerate() {
        (holding.credits, holding.standing) = (credits, 900 - 100 * seat as i32);
    }
    let plot = PlotId::all().find(|plot| colony.plot(*plot).is_free());
    let mut market = Market::sell(plot.unwrap(), &colony, &rules());
    let ticks = rules().declare_ticks.into();
    run(&mut market, [0; SEATS], ticks);
    assert_eq!(market.stage, Stage::Auction(rules().auction_ticks));
    assert_eq!(market.leader(), None);
    (market, colony)
}

/// Runs the clock out with nobody walking, and settles.
fn close(market: &mut Market, colony: &mut Colony) -> Vec<Event> {
    let mut events = Vec::new();
    while market.step([0; SEATS], &rules(), &mut events) {}
    market.settle(colony, &mut events);
    events
}

fn plot(market: &Market) -> PlotId {
    match market.lot {
        Lot::Plot(plot) => plot,
        Lot::Good(good) => panic!("{good:?}"),
    }
}

#[test]
fn the_highest_bid_when_the_time_ends_gets_the_plot_and_pays_it() {
    let (mut market, mut colony) = sale([700, 650, 600, 550]);
    run(&mut market, [UP, UP, 0, 0], 10);
    run(&mut market, [0, UP, 0, 0], 10);
    run(&mut market, [UP, 0, 0, 0], 4);
    let (seat, price) = market.leader().unwrap();
    assert_eq!(seat, SeatId(1));
    market.settle(&mut colony, &mut Vec::new());
    let plot = plot(&market);
    assert!(colony.plot(plot).is_free(), "not before the time ends");
    let events = close(&mut market, &mut colony);
    let won = Some((seat, price));
    assert!(events.contains(&Event::Auctioned { plot, won }));
    assert!(trades(&events).is_empty(), "it is no one's to sell");
    assert_eq!(colony.plot(plot).owner, Some(seat));
    let credits = colony.holdings.map(|holding| holding.credits);
    assert_eq!(credits, [700, 650 - price, 600, 550]);
    assert!(price > i32::from(rules().sale.opening));
}

#[test]
fn equal_bids_go_to_the_lowest_standing() {
    let (mut market, _) = sale([700; SEATS]);
    run(&mut market, [UP, UP, UP, 0], 20);
    assert_eq!(market.leader().unwrap().0, SeatId(2));
    // Less than a credit apart is the same price.
    market.traders[0].line += 1;
    assert_eq!(market.leader().unwrap().0, SeatId(2));
}

#[test]
fn nobody_gets_a_plot_that_nobody_bids_for() {
    let (mut market, mut colony) = sale([700, 700, 100, 700]);
    // The third can't pay the opening price, however far they walk.
    run(&mut market, [0, 0, UP, 0], 60);
    let events = close(&mut market, &mut colony);
    let plot = plot(&market);
    assert!(events.contains(&Event::Auctioned { plot, won: None }));
    assert!(colony.plot(plot).is_free());
    assert_eq!(colony.holding(SeatId(2)).credits, 100);
}

#[test]
fn a_bid_goes_no_higher_than_the_purse() {
    let (mut market, _) = sale([473, 0, 0, 0]);
    run(&mut market, [UP, 0, 0, 0], 200);
    assert_eq!(market.leader(), Some((YOU, 473)));
}

#[test]
fn backing_down_gives_up_the_lead_and_brings_the_prices_back() {
    let (mut market, _) = sale([2000, 700, 0, 0]);
    let view = (market.low, market.high);
    run(&mut market, [UP, UP, 0, 0], 20);
    run(&mut market, [UP, 0, 0, 0], 80);
    assert!(market.high > view.1, "the view climbed");
    assert_eq!(market.offer(SeatId(1)), None, "and left the other behind");
    run(&mut market, [-1, 0, 0, 0], 200);
    assert_eq!(market.leader(), None);
    assert_eq!((market.low, market.high), view);
    let outside = market.outside(Side::Buy);
    assert_eq!(market.traders.map(|trader| trader.line), [outside; SEATS]);
    run(&mut market, [0, UP, 0, 0], 2);
    assert_eq!(market.leader().unwrap().0, SeatId(1));
}

/// A sale with one bid standing and one tick left.
fn last_tick() -> Market {
    let (mut market, _) = sale([5000, 5000, 0, 0]);
    run(&mut market, [UP, 0, 0, 0], 20);
    market.stage = Stage::Auction(1);
    market
}

#[test]
fn a_raise_leaves_time_to_answer_it_and_a_smaller_one_does_not() {
    let last_call = rules().sale.last_call_ticks;
    let raise = i32::from(rules().sale.least_raise) * CREDIT;
    let next = |rise: i32| {
        let mut market = last_tick();
        let answered = market.answered.unwrap();
        market.traders[1].line = answered + rise;
        let is_on = market.step([0; SEATS], &rules(), &mut Vec::new());
        (is_on, market.left())
    };
    assert_eq!(next(raise), (true, last_call));
    assert_eq!(next(raise - 1), (false, 0));

    // A walk adds up to a raise, however little each tick of it is.
    let mut market = last_tick();
    market.stage = Stage::Auction(5);
    run(&mut market, [UP, 0, 0, 0], 4);
    assert!(market.left() > last_call - 4, "{}", market.left());
}

#[test]
fn going_down_and_up_again_buys_no_time() {
    let (mut market, _) = sale([5000, 0, 0, 0]);
    run(&mut market, [UP, 0, 0, 0], 40);
    let mut ticks = 0;
    let mut events = Vec::new();
    while market.step([[-1, UP][ticks / 10 % 2], 0, 0, 0], &rules(), &mut events) {
        ticks += 1;
        assert!(ticks < 400, "it never ends");
    }
}

#[test]
fn the_clock_does_not_rush_the_last_call() {
    let last_call = rules().sale.last_call_ticks;
    let (mut market, _) = sale([700; SEATS]);
    run(&mut market, [0; SEATS], 1);
    let rushed = rules().auction_ticks - rules().idle_rush;
    assert_eq!(market.left(), rushed);
    market.stage = Stage::Auction(last_call);
    run(&mut market, [0; SEATS], 1);
    assert_eq!(market.left(), last_call - 1);
}
