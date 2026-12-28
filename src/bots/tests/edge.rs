//! What a bot makes of its race's edge.

use super::*;
use crate::bots::land::Values;
use crate::sim::Race;

/// Where everything counts the same.
const LEVEL: Values = Values {
    goods: [100; 4],
    power: 100,
};

/// A colony in which everyone is a Stray and everything costs 30, but the bot is
/// of this race.
fn colony(race: Race) -> Colony {
    let mut colony = super::land::colony();
    for cat in &mut colony.cats {
        cat.race = Race::Stray;
    }
    colony.cats[usize::from(BOT.0)].race = race;
    colony
}

#[test]
fn a_bot_counts_what_each_race_s_plots_make() {
    let rules = Rules::standard();
    let mut colony = colony(Race::Sphynx);
    let plot = super::land::plots(&colony, Terrain::Mixed)[0];
    let made = |colony: &Colony, job| {
        let eye = Temper::Steward.eye(BOT, colony, &rules);
        eye.worth(plot, job, &LEVEL)
    };
    assert_eq!(made(&colony, Good::Power), 30, "a free one as its own");
    assert_eq!(made(&colony, Good::Alloy), 20);
    colony.plots[usize::from(plot.0)].owner = Some(SeatId(0));
    assert_eq!(made(&colony, Good::Power), 20, "a Stray's is a Stray's");
    colony.plots[usize::from(plot.0)].owner = Some(BOT);
    assert_eq!(made(&colony, Good::Power), 30);
}

#[test]
fn a_calico_bot_moves_a_human_for_less_as_it_pays_for_no_outfit() {
    let rules = Rules::standard();
    let least = |race| {
        let colony = colony(race);
        let eye = Temper::Steward.eye(BOT, &colony, &rules);
        let gain = (0..1000).find(|more| eye.is_worth_moving(*more));
        (eye.human_cost(), eye.next_outfit(), gain)
    };
    assert_eq!(least(Race::Void), (105, 25, Some(200)));
    assert_eq!(least(Race::Calico), (90, 0, Some(80)));
}

#[test]
fn a_siamese_bot_goes_to_the_store_s_line_when_its_own_price_there_is_right() {
    let rules = Rules::standard();
    // It pays 38 at the line of 42, and is paid 20 at that of 18.
    let sight = |side, favour: u16, whim, rival: Option<i32>| {
        let mut view = auction(side, if side == Side::Buy { 2 } else { 9 });
        let market = market(&mut view);
        market.traders[usize::from(BOT.0)].favour = favour;
        if let Some(line) = rival {
            let trader = &mut market.traders[0];
            trader.side = if side == Side::Buy {
                Side::Sell
            } else {
                Side::Buy
            };
            (trader.line, trader.stock, trader.credits) = (line * CREDIT, 5, 1000);
        }
        let mut weights = rules.bots.steward;
        (weights.ask_first, weights.ask_last) = (100, 100);
        let rules = &rules;
        let sight = Sight::of(Good::Rations, (market, BOT, 0), (&weights, whim), rules);
        match side {
            Side::Buy => sight.buy_up_to / CREDIT,
            Side::Sell => sight.sell_down_to / CREDIT,
        }
    };
    // Worth 39 to it, or 37, as the auction opens.
    assert_eq!(sight(Side::Buy, 10, 130, None), 42);
    assert_eq!(sight(Side::Buy, 0, 130, None), 39);
    assert_eq!(sight(Side::Buy, 10, 125, None), 37);
    assert_eq!(sight(Side::Buy, 10, 130, Some(40)), 39, "another is nearer");
    assert_eq!(sight(Side::Buy, 10, 130, Some(42)), 39, "or is there first");
    assert_eq!(sight(Side::Sell, 10, 65, None), 18);
    assert_eq!(sight(Side::Sell, 0, 65, None), 19);
    assert_eq!(sight(Side::Sell, 10, 70, None), 21);
    assert_eq!(sight(Side::Sell, 10, 65, Some(19)), 19, "another is nearer");
    assert_eq!(sight(Side::Sell, 10, 65, Some(18)), 19, "or is there first");
}
