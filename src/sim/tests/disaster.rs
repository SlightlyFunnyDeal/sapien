//! The disasters of the later worlds: what they stop, and what lava and a rock leave.

use super::happening::{due, next_round};
use super::upkeep::alone;
use super::*;

fn struck(game: &Game) -> Vec<PlotId> {
    game.colony.happening.as_ref().unwrap().struck.clone()
}

/// This event where `humans` are at work, on a map with this kind of land all over, and
/// the plots it took.
fn strike(event: ColonyEvent, land: Terrain, humans: &[PlotId], seed: u64) -> (Game, Vec<PlotId>) {
    let mut game = due(event);
    game.chance.events = Dice::new(seed, 11);
    for plot in &mut game.colony.plots {
        plot.terrain = plot.terrain.map(|_| land);
    }
    for plot in humans {
        give(&mut game, *plot, YOU, Some(Good::Rations));
    }
    idle(&mut game, 1);
    let struck = struck(&game);
    (game, struck)
}

fn eruption(land: Terrain, humans: &[PlotId], seed: u64) -> (Game, Vec<PlotId>) {
    strike(ColonyEvent::Eruption, land, humans, seed)
}

fn collision(humans: &[PlotId]) -> (Game, Vec<PlotId>) {
    strike(ColonyEvent::Collision, Terrain::Mixed, humans, 1)
}

#[test]
fn an_overgrowth_stops_every_power_plot_for_a_round_and_they_are_fed() {
    let mut game = due(ColonyEvent::Overgrowth);
    let jobs = [Good::Power, Good::Power, Good::Alloy];
    let plots = jobs.map(|job| own(&mut game, YOU, Terrain::Flat, Some(job)));
    let rival = own(&mut game, RIVAL, Terrain::Hills, Some(Good::Power));
    assert_eq!(made(&mut game, &plots), [0, 0, 1]);
    assert_eq!(game.colony.plot(rival).produced, 0, "anybody's");
    let mut expected = vec![plots[0], plots[1], rival];
    expected.sort_unstable_by_key(|plot| plot.0);
    assert_eq!(struck(&game), expected);
    assert_eq!(game.colony.holding(YOU).stock[0], 50 - 4);
    game.secrets.deck.clear();
    next_round(&mut game);
    assert_eq!(game.colony.happening, None);
    assert_eq!(made(&mut game, &plots[..2]), [4, 4], "it was cut back");
}

#[test]
fn an_overgrowth_without_a_power_plot_strikes_nobody() {
    let mut game = due(ColonyEvent::Overgrowth);
    own(&mut game, YOU, Terrain::Hills, Some(Good::Alloy));
    idle(&mut game, 1);
    assert_eq!(struck(&game), []);
}

#[test]
fn lava_comes_up_on_three_plots_side_by_side_where_somebody_works() {
    let human = PlotId::at(1, 3);
    let mut starts = Vec::new();
    for seed in 0..30 {
        let (game, struck) = eruption(Terrain::Flat, &[human], seed);
        let [first, ..] = struck[..] else {
            panic!("somebody works");
        };
        let row: Vec<_> = (0..3).map(|by| PlotId(first.0 + by)).collect();
        assert_eq!(struck, row);
        assert!(struck.contains(&human) && struck.iter().all(|it| it.row() == 3));
        starts.push(first.column());
        assert_eq!(game.colony.plot(human).owner, Some(YOU));
    }
    starts.sort_unstable();
    starts.dedup();
    assert_eq!(starts, [0, 1], "wherever three fit");
}

#[test]
fn lava_stays_off_the_base_and_finds_nobody_between_it_and_the_edge() {
    // The port is in the middle of the map, and here at the edge of three plots.
    let mut game = due(ColonyEvent::Eruption);
    game.colony.port = PlotId::at(2, 0);
    let middle = PlotId::at(4, 2);
    game.colony.plots.swap(2, usize::from(middle.0));
    let cramped = game.colony.plot_mut(PlotId::at(1, 0));
    (cramped.terrain, cramped.owner) = (Some(Terrain::Flat), Some(YOU));
    cramped.human = Some(Worker::new(Good::Power));
    idle(&mut game, 1);
    assert_eq!(struck(&game), [], "two plots are no room for it");
}

#[test]
fn there_is_no_eruption_among_hills_or_where_nobody_works() {
    let human = PlotId::at(1, 3);
    assert_eq!(eruption(Terrain::Hills, &[human], 7).1, []);
    assert_eq!(eruption(Terrain::Flat, &[], 7).1, []);
}

#[test]
fn a_plot_under_lava_makes_nothing_and_is_hills_from_the_next_round_on() {
    let human = PlotId::at(0, 3);
    let (mut game, struck) = eruption(Terrain::Fertile, &[human], 7);
    let [_, beside, _] = struck[..] else {
        panic!("{struck:?}");
    };
    let hills = |game: &Game| -> Vec<_> {
        let is_hill = |plot: &PlotId| game.colony.plot(*plot).terrain == Some(Terrain::Hills);
        PlotId::all().filter(is_hill).collect()
    };
    let richness = game.secrets.richness.clone();
    assert_eq!(made(&mut game, &[human]), [0]);
    assert_eq!(game.colony.holding(YOU).stock[0], 50 - 2, "they ate");
    assert_eq!(hills(&game), [], "it has not cooled yet");
    game.secrets.deck.clear();
    next_round(&mut game);
    assert_eq!(hills(&game), struck);
    assert_eq!(game.secrets.richness, richness);
    assert!(game.colony.plot(beside).is_free(), "it can be claimed");
    let plot = game.colony.plot(human);
    assert_eq!((plot.owner, plot.makes()), (Some(YOU), Some(Good::Rations)));
    assert_eq!(made(&mut game, &[human]), [1], "as on any Hills");
}

#[test]
fn a_deep_freeze_stops_every_plot_at_work_that_no_vent_keeps_warm() {
    let mut game = due(ColonyEvent::DeepFreeze);
    (game.rules.production.power, game.rules.production.warmth) = ([2, 0, 2, 2], Some(1));
    alone(&mut game, PlotId::at(1, 1));
    let [vent, beside, corner, far] =
        [(1, 1), (2, 1), (2, 2), (7, 3)].map(|(x, y)| PlotId::at(x, y));
    for (plot, seat, job) in [
        (vent, YOU, Good::Rations),
        (beside, RIVAL, Good::Alloy),
        (corner, YOU, Good::Alloy),
        (far, RIVAL, Good::Power),
    ] {
        give(&mut game, plot, seat, Some(job));
    }
    assert_eq!(made(&mut game, &[vent, beside, corner, far]), [4, 2, 0, 0]);
    assert_eq!(struck(&game), [corner, far], "and nobody else's");
    let left = game.colony.holding(YOU).stock;
    assert_eq!(left[..2], [50 - 3 + 4, 50 - 2], "they had their upkeep");
}

#[test]
fn a_rock_stops_the_plot_it_hits_and_those_round_it_but_not_the_base() {
    // The base is in the middle.
    for ((x, y), others) in [((3, 2), 7), ((0, 0), 3), ((7, 4), 5)] {
        let human = PlotId::at(x, y);
        let (game, struck) = collision(&[human]);
        assert_eq!(struck[0], human, "somebody works there");
        assert_eq!(struck.len(), 1 + others, "{struck:?}");
        let is_round = |plot: &PlotId| human.steps_to(*plot) == 1 && *plot != game.colony.port;
        assert!(struck[1..].iter().all(is_round), "{struck:?}");
    }
    assert_eq!(collision(&[]).1, [], "nobody works, so it goes by");
}

#[test]
fn a_rock_hits_any_plot_at_work_and_the_others_near_it_make_nothing() {
    let mut game = due(ColonyEvent::Collision);
    let humans = [(1, 1), (2, 1), (7, 3)].map(|(x, y)| PlotId::at(x, y));
    for plot in humans {
        game.colony.plot_mut(plot).terrain = Some(Terrain::Mixed);
        give(&mut game, plot, YOU, Some(Good::Alloy));
    }
    let mut hits = Vec::new();
    for seed in 0..20 {
        let mut game = game.clone();
        game.chance.events = Dice::new(seed, 11);
        let made = made(&mut game, &humans);
        let hit = struck(&game)[0];
        let expected = if hit == humans[2] {
            [2, 2, 0]
        } else {
            [0, 0, 2]
        };
        assert_eq!(made, expected);
        hits.push(hit);
    }
    assert!(humans.iter().all(|plot| hits.contains(plot)), "{hits:?}");
}

#[test]
fn everybody_sees_the_nepeta_a_rock_lays_open_and_no_other() {
    let human = PlotId::at(3, 2);
    let (mut game, _) = collision(&[human]);
    let known = |game: &Game, seat| {
        let plots = game.view(seat).colony.plots;
        let known = plots.iter().enumerate();
        known
            .filter_map(|(at, plot)| Some((at, plot.richness?)))
            .collect::<Vec<_>>()
    };
    let before = due(ColonyEvent::Collision);
    for seat in SeatId::ALL {
        assert_eq!(known(&before, seat), [], "nobody has looked");
        assert_eq!(known(&game, seat), [(usize::from(human.0), 4)], "{seat:?}");
    }
    game.secrets.deck.clear();
    next_round(&mut game);
    assert_eq!(game.colony.happening, None);
    assert_eq!(known(&game, RIVAL).len(), 1, "it stays");
}
