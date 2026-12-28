//! What a bot makes of plots that take more Power than elsewhere, or none.

use super::land::{colony, give, plots};
use super::*;
use crate::bots::land::Values;

/// To a bot that is short of Power, which counts for more to it than it costs.
const VALUES: Values = Values {
    goods: [3000, 5000, 4000, 7000],
    power: 2000,
};

#[test]
fn a_plot_is_worth_less_for_the_power_it_takes_beyond_the_usual() {
    let colony = colony();
    let vent = plots(&colony, Terrain::Fertile)[0];
    let mut rules = Rules::standard();
    let worth = |plot, job, rules: &Rules| {
        let eye = Temper::Steward.eye(BOT, &colony, rules);
        eye.worth(plot, job, &VALUES)
    };
    let [usual, volts] = [Good::Alloy, Good::Power].map(|job| worth(vent, job, &rules));
    rules.production.power = [2, 0, 2, 2];
    assert_eq!(worth(vent, Good::Alloy, &rules), usual - 200, "a unit more");
    assert_eq!(
        worth(vent, Good::Power, &rules),
        volts,
        "those make their own"
    );
    rules.production.warmth = Some(1);
    assert_eq!(
        worth(vent, Good::Alloy, &rules),
        usual + 200,
        "none by a vent"
    );
    assert_eq!(worth(vent, Good::Power, &rules), volts);
}

#[test]
fn what_a_plot_takes_counts_at_the_price_and_not_at_how_much_it_is_wanted() {
    let rules = Rules::standard();
    let mut colony = colony();
    let mixed = plots(&colony, Terrain::Mixed);
    give(&mut colony, mixed[0], Some(Good::Rations));
    let values = Temper::Steward.eye(BOT, &colony, &rules).values();
    assert!(
        values.goods[Good::Power as usize] > values.power,
        "it has none"
    );
}

#[test]
fn a_greenhouse_is_worth_what_it_makes_less_its_lamps() {
    let colony = colony();
    let mut rules = Rules::standard();
    (rules.production.greenhouse, rules.production.power) = (Some(5), [2, 0, 1, 1]);
    let eye = Temper::Steward.eye(BOT, &colony, &rules);
    for terrain in [Terrain::Hills, Terrain::Flat] {
        let plot = plots(&colony, terrain)[0];
        assert_eq!(eye.worth(plot, Good::Rations, &VALUES), 1500 - 200);
    }
}

#[test]
fn a_bot_lays_in_as_much_power_as_its_next_human_may_need() {
    let mut colony = colony();
    colony.holdings[usize::from(BOT.0)].credits = 1000;
    let mut rules = Rules::standard();
    let ahead = |rules: &Rules| {
        let eye = Temper::Steward.eye(BOT, &colony, rules);
        [Good::Rations, Good::Power].map(|good| eye.ahead(good))
    };
    let [rations, power] = ahead(&rules);
    assert!(rations > 0 && power == rations);
    rules.production.power = [2, 0, 1, 1];
    assert_eq!(ahead(&rules), [rations, 2 * power]);
}

#[test]
fn a_bot_surveys_as_readily_where_every_job_there_takes_more_power() {
    let mut colony = colony();
    let hill = plots(&colony, Terrain::Hills)[0];
    give(&mut colony, hill, None);
    let mut rules = Rules::standard();
    let mut wanted = |power| {
        rules.production.power = power;
        [60, 100, 110, 120, 130, 140, 200].map(|price| {
            colony.prices[Good::Nepeta as usize] = price;
            Temper::Steward.eye(BOT, &colony, &rules).unsurveyed()
        })
    };
    let usual = wanted([1, 0, 1, 1]);
    assert!(usual.contains(&None) && usual.contains(&Some(hill)));
    assert_eq!(wanted([2, 0, 2, 2]), usual);
}
