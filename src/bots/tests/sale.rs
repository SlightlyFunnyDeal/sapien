//! Bots at the sale of a plot.

use super::*;

/// A sale with this much of the clock left, where the bot has `credits` and
/// the seat before it bids `rival`.
fn sale(left: u16, credits: i32, rival: Option<i32>) -> View {
    let mut view = auction(Side::Buy, 0);
    let free = PlotId::all().find(|plot| view.colony.plot(*plot).is_free());
    view.colony.prices = [30; 4];
    view.colony.holdings[usize::from(BOT.0)].credits = credits;
    let market = market(&mut view);
    (market.lot, market.price) = (Lot::Plot(free.unwrap()), 160);
    (market.low, market.high) = (160 * CREDIT, 400 * CREDIT);
    (market.store, market.store_sells) = (0, 0);
    market.stage = Stage::Auction(left);
    for trader in &mut market.traders {
        trader.line = 159 * CREDIT;
    }
    market.traders[usize::from(BOT.0)].credits = credits;
    if let Some(rival) = rival {
        market.traders[0].line = rival * CREDIT;
    }
    view
}

/// What the plot is worth to the bot, give or take its whim.
fn worth(temper: Temper, view: &View) -> std::ops::RangeInclusive<i32> {
    let rules = Rules::standard();
    let Phase::Auction(market) = &view.phase else {
        panic!("{:?}", view.phase);
    };
    let Lot::Plot(plot) = market.lot else {
        panic!("{:?}", market.lot);
    };
    let eye = temper.eye(BOT, &view.colony, &rules);
    let whim = i32::from(rules.bots.whim);
    eye.price(plot, 100 - whim)..=eye.price(plot, 100 + whim)
}

/// Where the bot stands in the end, in credits.
fn end(temper: Temper, view: View) -> i32 {
    *lines(temper, view, 1500).last().unwrap() / CREDIT
}

#[test]
fn a_bot_opens_a_sale_and_beats_a_rival_by_a_raise() {
    for temper in Temper::ALL {
        let opening = end(temper, sale(400, 1000, None));
        assert!((160..165).contains(&opening), "{temper:?}: {opening}");
        let over = end(temper, sale(400, 1000, Some(200)));
        assert!((205..215).contains(&over), "{temper:?}: {over}");
    }
}

#[test]
fn a_bot_walks_out_when_a_plot_is_dearer_than_it_is_worth() {
    for temper in Temper::ALL {
        let mut view = sale(100, 5000, Some(1000));
        market(&mut view).traders[usize::from(BOT.0)].line = 200 * CREDIT;
        assert!(*worth(temper, &view).end() < 1000);
        assert!(end(temper, view) < 160, "{temper:?}");
    }
}

#[test]
fn a_bot_keeps_enough_for_a_human() {
    let turn = Rules::standard().turn;
    let human = i32::from(turn.human_price + turn.outfit_price);
    for temper in Temper::ALL {
        let view = sale(100, 280, Some(200));
        assert_eq!(*worth(temper, &view).end(), 280 - human);
        assert_eq!(end(temper, view), 159, "{temper:?}");
    }
}

#[test]
fn only_the_agitator_bids_past_a_plots_worth_and_then_it_backs_down() {
    for temper in Temper::ALL {
        let view = sale(400, 5000, None);
        let most = *worth(temper, &view).end();
        let early = end(temper, sale(400, 5000, Some(most)));
        let is_bluff = early > most;
        assert_eq!(is_bluff, temper == Temper::Agitator, "{temper:?}: {early}");

        let mut late = sale(100, 5000, None);
        market(&mut late).traders[usize::from(BOT.0)].line = (most + 50) * CREDIT;
        let after = end(temper, late);
        let slack = 6;
        assert!(after <= most + slack, "{temper:?}: {after} over {most}");
        assert!(after >= *worth(temper, &view).start() - slack);
    }
}
