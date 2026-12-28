//! What happens to the whole colony: the deck, and what each card does.

use super::*;

/// The last turn of a round without luck, with this the deck's next card.
pub(super) fn due(event: ColonyEvent) -> Game {
    let mut game = before(0);
    game.secrets.deck = vec![event];
    game
}

#[test]
fn the_deck_has_the_world_s_cards_in_an_order_of_the_seed_s() {
    let deck = |seed| World::of(WorldId::Temperate).deck(&mut Dice::new(seed, 11));
    let has_flood = |seed: &u64| {
        // A game of nine rounds takes them from the end.
        deck(*seed)[9..].contains(&ColonyEvent::Flood)
    };
    for (event, cards) in World::of(WorldId::Temperate).events {
        let held = deck(7).into_iter().filter(|it| *it == event).count();
        assert_eq!(held, usize::from(cards), "{event:?}");
    }
    assert_eq!(deck(7), deck(7));
    assert!((0..5).any(|seed| deck(seed) != deck(7)));
    let floods = (0..400).filter(has_flood).count();
    assert!((160..240).contains(&floods), "{floods} of 400 games");
}

#[test]
fn a_card_is_drawn_each_round_told_and_over_with_the_next() {
    let mut game = game();
    leave_table(&mut game);
    let next = *game.secrets.deck.last().unwrap();
    let events = until(&mut game, |phase| matches!(phase, Phase::Happening { .. }));
    assert_eq!(events.last(), Some(&Event::Happened(next)));
    assert_eq!(game.secrets.deck.len(), 17);
    let told = |game: &Game| game.view(RIVAL).colony.happening.map(|it| it.event);
    assert_eq!(told(&game), Some(next));
    let ticks = u32::from(game.rules.events.ticks);
    idle(&mut game, ticks - 1);
    assert!(matches!(game.phase, Phase::Happening { scene: 1, .. }));
    idle(&mut game, 5000);
    assert!(
        game.phase.is_pause(),
        "one person reads as long as they like"
    );
    game.step(&[(YOU, Input::Act)]);
    assert!(matches!(game.phase, Phase::Production(_)));
    until(&mut game, |phase| matches!(phase, Phase::Standings { .. }));
    assert_eq!(told(&game), Some(next));
    game.step(&[(YOU, Input::Act)]);
    assert_eq!(told(&game), None);
}

#[test]
fn a_lone_person_can_skip_it() {
    let mut game = due(ColonyEvent::Flood);
    idle(&mut game, 1);
    assert!(matches!(game.phase, Phase::Happening { .. }));
    game.step(&[(YOU, Input::Act)]);
    assert!(matches!(game.phase, Phase::Production(_)));
}

#[test]
fn a_flare_adds_to_power_and_a_quake_halves_alloy() {
    for (event, expected) in [
        (ColonyEvent::SolarFlare, [6, 4, 4]),
        (ColonyEvent::GravityQuake, [4, 2, 4]),
        (ColonyEvent::HumanHoliday, [3, 3, 3]),
    ] {
        let mut game = due(event);
        let plots = [
            (Terrain::Flat, Good::Power),
            (Terrain::Hills, Good::Alloy),
            (Terrain::Fertile, Good::Rations),
        ];
        let plots = plots.map(|(terrain, job)| own(&mut game, YOU, terrain, Some(job)));
        assert_eq!(made(&mut game, &plots), expected, "{event:?}");
    }
}

#[test]
fn a_flare_does_nothing_for_a_plot_that_stands_idle() {
    let mut game = due(ColonyEvent::SolarFlare);
    let plot = own(&mut game, YOU, Terrain::Flat, Some(Good::Power));
    game.colony.holding_mut(YOU).stock = [0; 4];
    assert_eq!(made(&mut game, &[plot]), [0]);
}

#[test]
fn a_blight_takes_the_rations_of_one_row_that_has_some() {
    let mut rows = Vec::new();
    for seed in 0..12 {
        let mut game = due(ColonyEvent::CropBlight);
        game.chance.events = Dice::new(seed, 11);
        // Two in the second row, one on another job there, and one in the fourth.
        let [first, second, power, other] =
            [(0, 1), (1, 1), (2, 1), (0, 3)].map(|(column, row)| PlotId::at(column, row));
        for (plot, job) in [
            (first, Good::Rations),
            (second, Good::Rations),
            (power, Good::Power),
            (other, Good::Rations),
        ] {
            let plot = game.colony.plot_mut(plot);
            (plot.terrain, plot.owner) = (Some(Terrain::Mixed), Some(YOU));
            plot.human = Some(Worker::new(job));
        }
        game.rules.production.crew = 9;
        let made = made(&mut game, &[first, second, power, other]);
        assert!(made == [0, 0, 2, 2] || made == [2, 2, 2, 0], "{made:?}");
        let struck = &game.colony.happening.as_ref().unwrap().struck;
        assert_eq!(struck.contains(&first), made[0] == 0);
        rows.push(struck[0].row());
    }
    assert!(rows.contains(&1) && rows.contains(&3), "{rows:?}");
}

#[test]
fn a_blight_without_crops_strikes_nobody() {
    let mut game = due(ColonyEvent::CropBlight);
    idle(&mut game, 1);
    assert_eq!(game.colony.happening.unwrap().struck, []);
}

#[test]
fn a_plot_that_is_stopped_is_no_help_to_others_on_its_job() {
    for (event, expected) in [
        (ColonyEvent::RaiderFleet, [2, 5, 5]),
        (ColonyEvent::Flood, [0, 4, 4]),
    ] {
        let mut game = due(event);
        let plots = [Terrain::Fertile, Terrain::Flat, Terrain::Flat]
            .map(|terrain| own(&mut game, YOU, terrain, Some(Good::Power)));
        assert_eq!(made(&mut game, &plots), expected, "{event:?}");
    }
}

#[test]
fn a_flood_stops_every_plot_by_the_river_and_they_are_fed_all_the_same() {
    let mut game = due(ColonyEvent::Flood);
    let low = own(&mut game, YOU, Terrain::Fertile, Some(Good::Power));
    let high = own(&mut game, YOU, Terrain::Flat, Some(Good::Power));
    assert_eq!(made(&mut game, &[low, high]), [0, 4]);
    assert_eq!(game.colony.holding(YOU).stock[0], 50 - 3);
    assert_eq!(game.colony.happening.unwrap().struck.len(), 10);
}

#[test]
fn a_quake_moves_nepeta_and_voids_the_surveys_of_where_it_was() {
    let mut game = due(ColonyEvent::GravityQuake);
    let port = game.colony.port;
    // Every plot tells apart from the others.
    game.secrets.richness = (0..PLOTS as u8).collect();
    for plot in PlotId::all() {
        game.secrets.survey(YOU, plot);
    }
    idle(&mut game, 1);
    let moved = |plot: &PlotId| game.secrets.richness[usize::from(plot.0)] != plot.0;
    let knows = |plot: &PlotId| game.view(YOU).colony.plot(*plot).richness.is_some();
    assert_eq!(PlotId::all().filter(moved).count(), 6);
    assert!(PlotId::all().all(|plot| moved(&plot) != knows(&plot)));
    assert!(!moved(&port));
    let mut left = game.secrets.richness.clone();
    left.sort_unstable();
    assert_eq!(left, (0..PLOTS as u8).collect::<Vec<_>>());
}

#[test]
fn raiders_empty_the_store_of_alloy_and_a_shuttle_fills_the_depot() {
    let mut game = due(ColonyEvent::RaiderFleet);
    let store = game.colony.store;
    idle(&mut game, 1);
    assert_eq!(game.colony.store, [store[0], store[1], 0, store[3]]);
    for (depot, filled) in [(3, 12), (14, 14)] {
        let mut game = due(ColonyEvent::SupplyShuttle);
        game.colony.depot = depot;
        idle(&mut game, 1);
        assert_eq!(game.colony.depot, filled);
    }
}

#[test]
fn a_holiday_calms_the_humans_and_never_below_nothing() {
    for (unrest, left) in [(3000, 2200), (500, 0)] {
        let mut game = due(ColonyEvent::HumanHoliday);
        game.secrets.unrest = unrest;
        idle(&mut game, 1);
        assert_eq!(game.secrets.unrest, left);
    }
}

#[test]
fn a_union_is_paid_for_each_human_or_they_mind() {
    for (credits, left, unrest) in [(100, 85, 0), (15, 0, 0), (12, 2, 300), (0, 0, 900)] {
        let mut game = due(ColonyEvent::UnionDrive);
        for _ in 0..3 {
            own(&mut game, YOU, Terrain::Flat, Some(Good::Power));
        }
        game.colony.holding_mut(YOU).credits = credits;
        let rival = game.colony.holding(RIVAL).credits;
        game.secrets.unrest = 0;
        idle(&mut game, 1);
        assert_eq!(game.colony.holding(YOU).credits, left);
        assert_eq!(game.secrets.unrest, unrest);
        assert_eq!(game.colony.holding(RIVAL).credits, rival);
    }
}

/// A game after a sandstorm came for these plots of yours, on this job, and how many
/// of them it left alone.
fn stormy(plots: usize, job: Good) -> (Game, Vec<PlotId>) {
    let mut game = due(ColonyEvent::Sandstorm);
    let plots: Vec<_> = (0..plots)
        .map(|_| own(&mut game, YOU, Terrain::Flat, Some(job)))
        .collect();
    idle(&mut game, 1);
    (game, plots)
}

/// Plays on into the next round.
pub(super) fn next_round(game: &mut Game) {
    until(game, |phase| matches!(phase, Phase::Standings { .. }));
    game.step(&[(YOU, Input::Act)]);
    assert!(matches!(game.phase, Phase::LandRush(_)));
}

#[test]
fn a_sandstorm_buries_two_plots_at_work_and_never_the_same_twice() {
    for (plots, struck) in [(0, 0), (1, 1), (5, 2)] {
        let (mut game, plots) = stormy(plots, Good::Power);
        let buried = |game: &Game| -> Vec<_> {
            let is_buried = |plot: &PlotId| game.colony.plot(*plot).is_buried();
            plots.iter().copied().filter(is_buried).collect()
        };
        let mut told = game.colony.happening.clone().unwrap().struck;
        told.sort_unstable_by_key(|plot| plot.0);
        assert_eq!((told.len(), buried(&game)), (struck, told.clone()));
        game.secrets.deck = vec![ColonyEvent::Sandstorm];
        let before = buried(&game);
        next_round(&mut game);
        until(&mut game, |phase| matches!(phase, Phase::Happening { .. }));
        let again = game.colony.happening.clone().unwrap().struck;
        assert!(again.iter().all(|plot| !before.contains(plot)));
        assert_eq!(buried(&game).len(), (2 * struck).min(plots.len()));
    }
}

#[test]
fn a_buried_plot_takes_its_upkeep_and_makes_nothing_round_after_round() {
    let (mut game, plots) = stormy(3, Good::Power);
    for _ in 0..2 {
        game.colony.holding_mut(YOU).stock = [50; 4];
        let made = made(&mut game, &plots);
        let mut sorted = made.clone();
        sorted.sort_unstable();
        // Alone it is no crew either.
        assert_eq!(sorted, [0, 0, 4], "{made:?}");
        assert_eq!(game.colony.holding(YOU).stock[0], 50 - 4);
        game.secrets.deck = vec![ColonyEvent::RaiderFleet];
        next_round(&mut game);
        until(&mut game, |phase| matches!(phase, Phase::Happening { .. }));
    }
}

#[test]
fn a_buried_plot_takes_power_unless_that_is_what_it_makes() {
    for (job, power) in [(Good::Alloy, 48), (Good::Power, 50)] {
        let (mut game, plots) = stormy(2, job);
        game.colony.holding_mut(YOU).stock = [50; 4];
        assert_eq!(made(&mut game, &plots), [0, 0]);
        assert_eq!(game.colony.holding(YOU).stock[1], power, "{job:?}");
    }
}

#[test]
fn those_under_sand_may_walk_out_and_leave_their_plot_free_of_it() {
    let (mut game, plots) = stormy(2, Good::Power);
    assert!(plots.iter().all(|plot| game.colony.plot(*plot).is_buried()));
    game.rise(&mut vec![]).expect("one of the two leaves");
    let left = plots
        .iter()
        .filter(|plot| game.colony.plot(**plot).is_buried());
    assert_eq!((left.count(), at_work(&game)), (1, 1));
}

#[test]
fn whoever_is_dug_out_needs_a_new_outfit_and_keeps_an_upgrade() {
    let mut game = due(ColonyEvent::Sandstorm);
    let plot = own(&mut game, YOU, Terrain::Flat, Some(Good::Power));
    worker(&mut game, plot).upgrades = 2;
    idle(&mut game, 1);
    next_round(&mut game);
    your_turn_at(&mut game, Place::Map(plot.middle()));
    let late = game.step(&[(YOU, Input::Overwork)]);
    assert!(late.contains(&refused(Refusal::Buried)), "{late:?}");
    game.step(&[(YOU, Input::Act)]);
    let dug_out = Hands::human(None, 2);
    assert_eq!(the_turn(&mut game).hands, dug_out);
    assert_eq!(game.colony.plot(plot).human, None);
    let put_back = game.step(&[(YOU, Input::Act)]);
    assert!(put_back.contains(&refused(Refusal::Unequipped)));
    // Another human takes the place of one under sand as of any other.
    let mut buried = Worker::new(Good::Power);
    buried.is_buried = true;
    game.colony.plot_mut(plot).human = Some(buried);
    the_turn(&mut game).hands = Hands::human(Some(Good::Alloy), 0);
    game.step(&[(YOU, Input::Act)]);
    assert_eq!(game.colony.plot(plot).makes(), Some(Good::Alloy));
    assert!(matches!(
        the_turn(&mut game).hands,
        Hands::Human { job: None, .. }
    ));
}

/// A round's last turn with a jailbreak due and this many humans of yours at work.
fn locked_in(humans: usize) -> Game {
    let mut game = due(ColonyEvent::Jailbreak);
    for _ in 0..humans {
        own(&mut game, YOU, Terrain::Flat, Some(Good::Power));
    }
    game
}

fn at_work(game: &Game) -> usize {
    game.colony.jobs(YOU).count()
}

#[test]
fn a_jailbreak_lets_half_of_them_out_once_it_has_been_told() {
    let mut game = locked_in(5);
    game.secrets.deck.insert(0, ColonyEvent::SolarFlare);
    game.secrets.unrest = 6000;
    idle(&mut game, 1);
    assert_eq!(at_work(&game), 5, "they hear of it like anyone");
    let ticks = game.rules.events.ticks.into();
    idle(&mut game, ticks);
    assert!(game.phase.is_pause(), "it is read before anybody runs");
    let events = game.step(&[(YOU, Input::Act)]);
    assert!(events.contains(&Event::Rose(2)));
    assert!(matches!(game.phase, Phase::Uprising(_)));
    assert_eq!(at_work(&game), 3);
    until(&mut game, super::uprising::is_report);
    let told = game.step(&[(YOU, Input::Act)]);
    assert!(matches!(game.phase, Phase::Production(_)));
    let is_another = |event: &Event| matches!(event, Event::Happened(_) | Event::Rose(_));
    assert!(!told.iter().any(is_another), "one event a round");
    // The harvest follows, for those who stayed.
    until(&mut game, |phase| matches!(phase, Phase::Auction(_)));
    assert!(game.colony.plots.iter().any(|plot| plot.produced > 0));
    assert_eq!(game.colony.mood, Mood::Calm);
    assert!(game.secrets.unrest < 2500, "{}", game.secrets.unrest);
    // They cost double for one round of turns.
    next_round(&mut game);
    until(&mut game, |phase| matches!(phase, Phase::Turn(_)));
    let usual = i32::from(game.rules.turn.human_price);
    assert_eq!(game.colony.human_price, 2 * usual);
    game.secrets.deck.clear();
    until(&mut game, |phase| matches!(phase, Phase::Production(_)));
    assert_eq!(game.colony.human_price, usual);
}

#[test]
fn whoever_had_soup_stays_in_a_jailbreak() {
    let mut game = locked_in(5);
    let humans = game
        .colony
        .plots
        .iter_mut()
        .filter_map(|it| it.human.as_mut());
    humans.take(3).for_each(|human| human.had_soup = true);
    idle(&mut game, 1);
    let events = game.step(&[(YOU, Input::Act)]);
    assert!(events.contains(&Event::Rose(1)), "{events:?}");
}

#[test]
fn a_jailbreak_with_too_few_at_work_lets_nobody_out() {
    let mut game = locked_in(1);
    idle(&mut game, 1);
    let events = game.step(&[(YOU, Input::Act)]);
    assert!(matches!(game.phase, Phase::Production(_)), "{events:?}");
    assert_eq!(at_work(&game), 1);
}

#[test]
fn a_jailbreak_waits_at_the_bottom_when_the_humans_have_risen_already() {
    let (jailbreak, flare) = (ColonyEvent::Jailbreak, ColonyEvent::SolarFlare);
    for (deck, left) in [
        ([flare, flare, jailbreak], [jailbreak, flare]),
        // One that is not due stays where it is.
        ([flare, jailbreak, flare], [flare, jailbreak]),
    ] {
        let mut game = locked_in(4);
        game.secrets.deck = deck.to_vec();
        let mut events = Vec::new();
        game.phase = game.rise(&mut events).unwrap();
        game.phase = game.next_phase(&mut events);
        assert_eq!(events.last(), Some(&Event::Happened(flare)));
        assert_eq!(game.secrets.deck, left);
    }
    // In a round without an uprising it comes when it is due.
    let mut game = locked_in(4);
    game.secrets.deck = vec![flare, flare, jailbreak];
    idle(&mut game, 1);
    assert_eq!(game.secrets.deck, [flare, flare]);
}
