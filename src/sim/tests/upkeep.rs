//! Upkeep: what a plot takes on each world, and what comes of having too little.

use super::*;

/// A round of yours that ends its turns, with so much Power in hand and these rules
/// changed.
fn powered(power: i32, change: impl Fn(&mut ProductionRules)) -> Game {
    let mut game = before(0);
    change(&mut game.rules.production);
    game.colony.holding_mut(YOU).stock[1] = power;
    game
}

/// How much Power you had left, and how many of your plots went without.
fn paid(game: &mut Game) -> (i32, i32) {
    let events = until(game, |phase| matches!(phase, Phase::Production(_)));
    let short = events.iter().find_map(|event| match event {
        Event::Short {
            seat: YOU,
            good: Good::Power,
            units,
        } => Some(*units),
        _ => None,
    });
    (game.colony.holding(YOU).stock[1], short.unwrap_or(0))
}

#[test]
fn a_plot_that_can_have_only_a_part_of_its_power_takes_none_and_stands_idle() {
    for (power, left, idle_plots) in [(5, 1, 0), (4, 0, 0), (3, 1, 1), (1, 1, 2)] {
        let mut game = powered(power, |rules| rules.power = [2, 0, 2, 2]);
        let plots = [Good::Alloy, Good::Alloy, Good::Power]
            .map(|job| own(&mut game, YOU, Terrain::Mixed, Some(job)));
        let rules = game.rules.production.clone();
        assert_eq!(game.colony.need(YOU, Good::Power, &rules), 4);
        let unrest = game.secrets.unrest;
        assert_eq!(paid(&mut game), (left, idle_plots), "{power} units");
        let minds = &game.rules.unrest;
        let stirred = 3 * i32::from(minds.human) + idle_plots * i32::from(minds.unpowered);
        assert_eq!(game.secrets.unrest - unrest, stirred, "each plot once");
        let working = made(&mut game, &plots)
            .iter()
            .filter(|made| **made > 0)
            .count();
        assert_eq!(working as i32, 3 - idle_plots);
    }
}

/// Makes `vent` the only Fertile plot there is.
pub(super) fn alone(game: &mut Game, vent: PlotId) {
    for plot in &mut game.colony.plots {
        plot.terrain = plot.terrain.map(|_| Terrain::Mixed);
    }
    game.colony.plot_mut(vent).terrain = Some(Terrain::Fertile);
}

#[test]
fn a_vent_warms_its_own_plot_and_the_four_next_to_it() {
    for (vent, warm) in [
        ((3, 1), vec![(3, 0), (2, 1), (3, 1), (4, 1), (3, 2)]),
        ((0, 0), vec![(0, 0), (1, 0), (0, 1)]),
        // Where a row ends, the next one begins far away.
        ((8, 1), vec![(8, 0), (7, 1), (8, 1), (8, 2)]),
    ] {
        let mut game = powered(50, |rules| rules.warmth = Some(1));
        alone(&mut game, PlotId::at(vent.0, vent.1));
        let rules = game.rules.production.clone();
        let is_warm = |plot: &PlotId| game.colony.is_warm(*plot, &rules);
        let expected: Vec<_> = warm.into_iter().map(|(x, y)| PlotId::at(x, y)).collect();
        assert_eq!(PlotId::all().filter(is_warm).collect::<Vec<_>>(), expected);
        let nowhere = ProductionRules {
            warmth: None,
            ..rules
        };
        assert!(PlotId::all().all(|plot| !game.colony.is_warm(plot, &nowhere)));
    }
}

#[test]
fn a_warm_plot_takes_no_power_and_works_without() {
    let mut game = powered(2, |rules| {
        (rules.power, rules.warmth) = ([2, 0, 2, 2], Some(1));
    });
    alone(&mut game, PlotId::at(1, 1));
    let plots = [(1, 1), (0, 1), (0, 0), (8, 4)].map(|(x, y)| PlotId::at(x, y));
    for plot in plots {
        give(&mut game, plot, YOU, Some(Good::Alloy));
    }
    let rules = game.rules.production.clone();
    assert_eq!(
        game.colony.need(YOU, Good::Power, &rules),
        4,
        "the two cold"
    );
    assert_eq!(game.colony.demand(YOU, Good::Power, &game.rules), 4);
    assert_eq!(paid(&mut game), (0, 1));
    assert_eq!(made(&mut game, &plots), [2, 3, 3, 0], "and there is a crew");
}

#[test]
fn a_greenhouse_makes_as_much_on_any_land_and_its_lamps_take_power() {
    let lamps = |rules: &mut ProductionRules| {
        (rules.greenhouse, rules.power) = (Some(5), [2, 0, 1, 1]);
    };
    for terrain in [
        Terrain::Fertile,
        Terrain::Flat,
        Terrain::Hills,
        Terrain::Mixed,
    ] {
        let mut game = powered(3, lamps);
        let plot = own(&mut game, YOU, terrain, Some(Good::Rations));
        game.colony.plot_mut(plot).human.as_mut().unwrap().upgrades = 1;
        assert_eq!(made(&mut game, &[plot]), [6], "{terrain:?}");
        assert_eq!(game.colony.holding(YOU).stock[1], 1);
        let mut game = powered(1, lamps);
        let plot = own(&mut game, YOU, terrain, Some(Good::Rations));
        assert_eq!(made(&mut game, &[plot]), [0], "it is dark");
    }
    let mut game = powered(1, lamps);
    let plot = own(&mut game, YOU, Terrain::Hills, Some(Good::Alloy));
    assert_eq!(made(&mut game, &[plot]), [4], "other jobs are as elsewhere");
}
