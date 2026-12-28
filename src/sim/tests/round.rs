//! The round: what follows what, who goes first, and the table between.

use super::*;

const fn kind(phase: &Phase) -> &'static str {
    match phase {
        Phase::Arrival(_) => "arrival",
        Phase::Departure(_) => "departure",
        Phase::Standings { .. } => "standings",
        Phase::LandRush(_) => "rush",
        Phase::Turn(_) => "turn",
        Phase::Uprising(_) => "uprising",
        Phase::Happening { .. } => "event",
        Phase::Production(_) => "production",
        Phase::Auction(market) => match market.lot {
            Lot::Good(good) => good.name(),
            Lot::Plot(_) => "sale",
        },
        Phase::Over => "over",
    }
}

fn is_table(phase: &Phase) -> bool {
    matches!(phase, Phase::Standings { .. })
}

#[test]
fn a_round_goes_through_its_phases_and_back_to_the_table() {
    let mut game = game();
    assert_eq!(game.colony.round, 0);
    let mut seen = vec![kind(&game.phase)];
    game.step(&[(YOU, Input::Act)]);
    let mut closed = 0;
    while !is_table(&game.phase) {
        if seen.last() != Some(&kind(&game.phase)) {
            seen.push(kind(&game.phase));
        }
        let events = go_on(&mut game);
        closed += events
            .iter()
            .filter(|it| **it == Event::RoundClosed)
            .count();
    }
    // Nobody has any Nepeta yet, so its auction is skipped.
    let expected = [
        "standings",
        "departure",
        "rush",
        "turn",
        "event",
        "production",
        "Rations",
        "Power",
        "Alloy",
    ];
    assert_eq!(seen, expected);
    assert_eq!((game.colony.round, closed), (1, 1));
    idle(&mut game, 5000);
    assert!(
        is_table(&game.phase),
        "one person reads as long as they like"
    );
    game.step(&[(YOU, Input::Act)]);
    assert_eq!((game.colony.round, kind(&game.phase)), (2, "rush"));
}

/// The plot up for sale after each round's land rush, if one is, in a game
/// that is played on without any keys.
fn sales(seed: u64, rounds: u32, credits: i32) -> Vec<Option<PlotId>> {
    let mut game = Game::new(
        Rules::standard(),
        &World::of(WorldId::Temperate),
        [Seat::Bot; 4],
        seed,
    );
    let mut sales = Vec::new();
    while game.colony.round < rounds || !matches!(game.phase, Phase::Standings { .. } | Phase::Over)
    {
        let was_rush = matches!(game.phase, Phase::LandRush(_));
        for holding in &mut game.colony.holdings {
            holding.credits = credits;
        }
        game.step(&[]);
        if was_rush && !matches!(game.phase, Phase::LandRush(_)) {
            sales.push(match &game.phase {
                Phase::Auction(market) => match market.lot {
                    Lot::Plot(plot) => Some(plot),
                    Lot::Good(_) => None,
                },
                _ => None,
            });
        }
        if let Phase::Turn(turn) = &game.phase {
            let last = game.colony.order[SEATS - 1];
            assert!(turn.seat != last || sales.len() as u32 == game.colony.round);
        }
    }
    sales
}

#[test]
fn about_one_round_in_three_sells_a_free_plot_after_the_land_rush() {
    let all: Vec<_> = (0..12).map(|seed| sales(seed, 9, 700)).collect();
    assert!(
        all.iter()
            .all(|sales| sales.len() == 9 && sales[0].is_none())
    );
    let sold: Vec<PlotId> = all.iter().flatten().copied().flatten().collect();
    assert!((20..45).contains(&sold.len()), "{} of 96", sold.len());
    let port = World::of(WorldId::Temperate).port();
    assert!(sold.iter().all(|plot| *plot != port));
    assert!(sold.iter().any(|plot| *plot != sold[0]));
}

#[test]
fn nothing_is_sold_when_nobody_can_pay() {
    let opening = i32::from(Rules::standard().market.sale.opening);
    let count = |credits| sales(3, 9, credits).iter().flatten().count();
    assert!(count(opening) > 0);
    assert_eq!(count(opening - 1), 0);
}

#[test]
fn a_game_is_over_after_its_last_round_and_stays_so() {
    let mut rules = Rules::standard();
    assert_eq!(rules.rounds, 9);
    rules.rounds = 2;
    let mut game = Game::new(rules, &World::of(WorldId::Temperate), [Seat::Bot; 4], 7);
    let events = until(&mut game, |phase| *phase == Phase::Over);
    let count = |event| events.iter().filter(|it| **it == event).count();
    let (closed, over) = (count(Event::RoundClosed), count(Event::GameOver));
    assert_eq!((game.colony.round, closed, over), (2, 2, 1));
    let colony = game.colony.clone();
    for _ in 0..100 {
        let keys = SeatId::ALL.map(|seat| (seat, Input::Act));
        assert_eq!(game.step(&keys), []);
    }
    assert_eq!((&game.phase, &game.colony), (&Phase::Over, &colony));
}

#[test]
fn the_table_waits_for_every_person_or_for_its_clock() {
    let seats = [PERSON, Seat::Bot, PERSON, Seat::Bot];
    let table = || opened(seats, 7);
    let mut game = table();
    game.step(&[(YOU, Input::Act), (RIVAL, Input::Act)]);
    assert!(is_table(&game.phase));
    game.step(&[(SeatId(2), Input::Act)]);
    assert!(!is_table(&game.phase));

    let mut game = table();
    let ticks = u32::from(Rules::standard().standings.read_ticks);
    idle(&mut game, ticks - 1);
    assert!(is_table(&game.phase));
    idle(&mut game, 1);
    assert!(!is_table(&game.phase));
}

#[test]
fn the_lowest_standing_goes_first_and_equals_are_shuffled() {
    let order = |seed, credits: [i32; SEATS]| {
        let mut game = opened([PERSON; SEATS], seed);
        for (holding, credits) in game.colony.holdings.iter_mut().zip(credits) {
            holding.standing = credits;
        }
        game.step(&SeatId::ALL.map(|seat| (seat, Input::Act)));
        until(&mut game, |phase| !matches!(phase, Phase::Departure(_)));
        game.colony.order.map(|seat| seat.0)
    };
    for seed in 0..10 {
        assert_eq!(order(seed, [900, 100, 700, 300]), [1, 3, 2, 0]);
    }
    let firsts: Vec<_> = (0..40).map(|seed| order(seed, [5; SEATS])[0]).collect();
    assert!((0..4).all(|seat| firsts.contains(&seat)), "{firsts:?}");
}

#[test]
fn a_standing_counts_credits_goods_plots_and_humans() {
    let mut game = game();
    assert_eq!(game.colony.holding(YOU).standing, 700 + 5 * 30 + 3 * 25);
    own(&mut game, YOU, Terrain::Flat, Some(Good::Power));
    own(&mut game, YOU, Terrain::Flat, None);
    let holding = game.colony.holding_mut(YOU);
    (holding.credits, holding.stock) = (10, [1, 2, 3, 4]);
    game.colony.prices = [31, 26, 41, 71];
    game.colony.count_standings(&Rules::standard());
    let goods = 31 + 2 * 26 + 3 * 41 + 4 * 71;
    assert_eq!(game.colony.holding(YOU).standing, 10 + goods + 2 * 250 + 60);
    let hills = own(&mut game, YOU, Terrain::Hills, Some(Good::Alloy));
    for (upgrades, more) in [(0, 60), (1, 120), (2, 210), (3, 330)] {
        worker(&mut game, hills).upgrades = upgrades;
        let worth = game.colony.worth(YOU, &Rules::standard().standings);
        assert_eq!(worth.humans, 60 + more, "{upgrades}");
    }
    game.colony.plot_mut(hills).human = None;
    let worth = game.colony.worth(YOU, &Rules::standard().standings);
    assert_eq!(worth.humans, 60, "and nothing once off the plot");
    for holding in &mut game.colony.holdings {
        holding.standing = 5;
    }
    game.colony.holding_mut(SeatId(3)).standing = 5000;
}

#[test]
fn humans_arrive_by_the_port_s_alloy_which_burns_down() {
    let mut game = game();
    let mut round = |depot, alloy| {
        // The ship leaving opens the first round as a table opens the others.
        game.phase = Phase::Departure(Flight { left: 1 });
        (game.colony.depot, game.colony.store[2]) = (depot, alloy);
        game.step(&[]);
        (game.colony.depot, game.colony.store[2])
    };
    assert_eq!(round(12, 12), (12, 12), "none before the first round");
    assert_eq!(round(12, 12), (12 + 5, 6));
    assert_eq!(round(0, 6), (3, 0));
    assert_eq!(round(0, 3), (2, 0));
    assert_eq!(round(1, 400), (7, 394), "at most six");
}

#[test]
fn a_game_hides_what_its_plots_will_make() {
    let mut game = game();
    leave_table(&mut game);
    let plot = own(&mut game, YOU, Terrain::Fertile, Some(Good::Nepeta));
    game.secrets.richness[usize::from(plot.0)] = 4;
    until(&mut game, |phase| matches!(phase, Phase::Production(_)));
    for seat in SeatId::ALL {
        let view = game.view(seat);
        assert_eq!(view.colony.plot(plot).richness, None);
        assert_eq!(view.colony.plot(plot).produced, 0);
    }
}
