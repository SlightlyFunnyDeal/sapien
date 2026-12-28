//! Production: who eats first, what each plot makes, and how it shows.

use super::*;

#[test]
fn land_makes_what_it_is_good_for() {
    let land = [
        (Terrain::Fertile, [4, 1, 1]),
        (Terrain::Flat, [1, 4, 1]),
        (Terrain::Hills, [1, 1, 4]),
        (Terrain::Mixed, [2, 2, 2]),
    ];
    for (terrain, yields) in land {
        for (job, expected) in Good::ALL.into_iter().zip(yields) {
            let mut game = before(0);
            let plot = own(&mut game, YOU, terrain, Some(job));
            assert_eq!(made(&mut game, &[plot]), [expected], "{terrain:?} {job:?}");
            // Of the 50 it had, the cat ate one and the human another.
            let left = [48, 50, 0][job as usize];
            let stock = game.colony.holding(YOU).stock[job as usize];
            assert_eq!(stock, left + i32::from(expected), "{terrain:?} {job:?}");
        }
    }
}

#[test]
fn nepeta_comes_from_how_rich_the_plot_is() {
    for rich in 0..=4 {
        let mut game = before(0);
        let plot = own(&mut game, YOU, Terrain::Fertile, Some(Good::Nepeta));
        game.secrets.richness[usize::from(plot.0)] = rich;
        assert_eq!(made(&mut game, &[plot]), [rich]);
        assert_eq!(game.colony.holding(YOU).stock[3], i32::from(rich));
    }
}

#[test]
fn luck_adds_or_takes_one_and_never_goes_below_nothing() {
    for (luck, expected) in [(-1, [0, 3]), (1, [2, 5])] {
        let mut game = before(luck);
        let poor = own(&mut game, YOU, Terrain::Flat, Some(Good::Alloy));
        let good = own(&mut game, YOU, Terrain::Hills, Some(Good::Alloy));
        assert_eq!(made(&mut game, &[poor, good]), expected);
    }
    let mut game = before(-1);
    let plot = own(&mut game, YOU, Terrain::Flat, Some(Good::Nepeta));
    game.secrets.richness[usize::from(plot.0)] = 0;
    assert_eq!(made(&mut game, &[plot]), [0]);
}

#[test]
fn three_working_plots_on_one_job_make_one_more_each() {
    let crew = |others: usize, rations: i32| {
        let mut game = before(0);
        let plots: Vec<_> = (0..=others)
            .map(|_| own(&mut game, YOU, Terrain::Flat, Some(Good::Power)))
            .collect();
        own(&mut game, RIVAL, Terrain::Flat, Some(Good::Power));
        own(&mut game, YOU, Terrain::Flat, Some(Good::Rations));
        game.colony.holding_mut(YOU).stock[0] = rations;
        made(&mut game, &plots)
    };
    assert_eq!(crew(1, 50), [4, 4], "a rival's plot doesn't count");
    assert_eq!(crew(2, 50), [5, 5, 5]);
    assert_eq!(crew(2, 3), [4, 4, 0], "nor one that stands idle");
}

#[test]
fn the_cat_eats_first_and_then_the_humans_in_the_order_of_their_plots() {
    for (rations, unfed, expected, missing) in [
        (0, true, [0, 0], 3),
        (1, false, [0, 0], 2),
        (2, false, [4, 0], 1),
        (3, false, [4, 4], 0),
    ] {
        let mut game = before(0);
        let first = own(&mut game, YOU, Terrain::Hills, Some(Good::Alloy));
        let second = own(&mut game, YOU, Terrain::Hills, Some(Good::Alloy));
        game.colony.holding_mut(YOU).stock[0] = rations;
        let events = until(&mut game, |phase| matches!(phase, Phase::Auction(_)));
        assert_eq!(made(&mut game, &[first, second]), expected);
        let holding = *game.colony.holding(YOU);
        assert_eq!((holding.is_unfed, holding.stock[0]), (unfed, 0));
        let short = Event::Short {
            seat: YOU,
            good: Good::Rations,
            units: missing,
        };
        assert_eq!(events.contains(&short), missing > 0);
    }
}

#[test]
fn a_plot_without_power_makes_nothing_unless_it_makes_power() {
    let mut game = before(0);
    let alloy = own(&mut game, YOU, Terrain::Hills, Some(Good::Alloy));
    let power = own(&mut game, YOU, Terrain::Flat, Some(Good::Power));
    let late = own(&mut game, YOU, Terrain::Mixed, Some(Good::Rations));
    game.colony.holding_mut(YOU).stock[1] = 1;
    let mut plots = [alloy, late];
    plots.sort_by_key(|plot| plot.0);
    let events = until(&mut game, |phase| matches!(phase, Phase::Auction(_)));
    let shown = made(&mut game, &plots);
    assert!(shown[0] > 0 && shown[1] == 0, "{shown:?}");
    assert_eq!(made(&mut game, &[power]), [4]);
    assert_eq!(
        game.colony.holding(YOU).stock[1],
        4,
        "this round's comes late"
    );
    assert!(events.contains(&Event::Short {
        seat: YOU,
        good: Good::Power,
        units: 1
    }));
    assert_eq!(game.colony.holding(YOU).stock[0] > 46, plots[0] == late);
}

#[test]
fn what_is_made_shows_a_unit_at_a_time_and_is_handed_over_with_the_last() {
    let mut game = before(0);
    let few = own(&mut game, YOU, Terrain::Mixed, Some(Good::Alloy));
    let many = own(&mut game, RIVAL, Terrain::Hills, Some(Good::Alloy));
    until(&mut game, |phase| matches!(phase, Phase::Production(_)));
    assert_eq!(game.colony.plot(many).produced, 0);
    let dot = u32::from(Rules::standard().production.dot_ticks);
    for shown in 1..=4 {
        let events = idle(&mut game, dot);
        let last = (shown == 4).then_some(Event::Harvested);
        let told: Vec<_> = [Event::Produced(shown)].into_iter().chain(last).collect();
        assert_eq!(events, told);
        assert_eq!(game.colony.plot(few).produced, shown.min(2));
        assert_eq!(game.colony.plot(many).produced, shown);
        assert_eq!(game.phase.is_pause(), shown == 4);
        let handed_over = if shown == 4 { 4 } else { 0 };
        assert_eq!(game.colony.holding(RIVAL).stock[2], handed_over);
    }
    idle(&mut game, 5000);
    assert!(
        game.phase.is_pause(),
        "one person looks as long as they like"
    );
    game.step(&[(YOU, Input::Act)]);
    assert!(matches!(game.phase, Phase::Auction(_)));
    assert_eq!(game.colony.holding(RIVAL).stock[2], 4, "and only once");
}

#[test]
fn an_early_space_brings_up_the_whole_harvest_and_the_next_goes_on_from_it() {
    let mut game = before(0);
    game.seats[usize::from(RIVAL.0)] = PERSON;
    let plot = own(&mut game, RIVAL, Terrain::Hills, Some(Good::Alloy));
    until(&mut game, |phase| matches!(phase, Phase::Production(_)));
    // Whoever is in a hurry alone changes nothing, and has seen nothing yet.
    let dots = 4 * u32::from(Rules::standard().production.dot_ticks);
    let mut slow = game.clone();
    slow.step(&[(YOU, Input::Act)]);
    idle(&mut slow, dots - 2);
    assert!(!slow.phase.is_pause());
    assert_eq!(slow.view(YOU).ready, [true, false, false, false]);
    idle(&mut slow, 1);
    assert!(slow.phase.is_pause());
    assert_eq!(slow.view(YOU).ready, [false; SEATS]);

    let both = [(YOU, Input::Act), (RIVAL, Input::Act)];
    let all = [Event::Produced(4), Event::Harvested];
    assert_eq!(game.step(&both), all);
    assert!(game.phase.is_pause());
    assert_eq!(game.view(YOU).ready, [false; SEATS]);
    assert_eq!(game.colony.plot(plot).produced, 4);
    assert_eq!(game.colony.holding(RIVAL).stock[2], 4);
    game.step(&both);
    assert!(matches!(game.phase, Phase::Auction(_)));
    assert_eq!(game.colony.holding(RIVAL).stock[2], 4);
}

#[test]
fn a_human_makes_one_more_for_each_upgrade_on_any_job() {
    let mut game = before(0);
    let plots = [
        (Good::Alloy, 1, 5),
        (Good::Rations, 2, 3),
        (Good::Power, 3, 4),
    ]
    .map(|(job, upgrades, makes)| {
        let plot = own(&mut game, YOU, Terrain::Hills, Some(job));
        worker(&mut game, plot).upgrades = upgrades;
        (plot, makes)
    });
    assert_eq!(made(&mut game, &plots.map(|it| it.0)), plots.map(|it| it.1));
}
