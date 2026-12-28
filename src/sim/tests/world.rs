//! Worlds and their maps: the land, the same for a seed, the plots' places and
//! what a world changes in the rules.

use super::*;

fn map(seed: u64) -> Vec<Plot> {
    World::of(WorldId::Temperate).lay_out(&mut Dice::new(seed, 3))
}

#[test]
fn every_map_has_the_same_land_in_new_places() {
    for seed in 0..50 {
        let map = map(seed);
        let count = |terrain| map.iter().filter(|plot| plot.terrain == terrain).count();
        let land = [
            Terrain::Fertile,
            Terrain::Hills,
            Terrain::Mixed,
            Terrain::Flat,
        ];
        assert_eq!(map.len(), PLOTS);
        assert_eq!(land.map(|it| count(Some(it))), [10, 10, 8, 16]);
        assert_eq!(map[22].terrain, None, "the port is in the middle");
        assert_eq!(PlotId(22), PlotId::at(4, 2));
        let is_river = |column: &u8| {
            let plot = |row| usize::from(PlotId::at(*column, row).0);
            (0..5).all(|row| map[plot(row)].terrain == Some(Terrain::Fertile))
        };
        let rivers: Vec<u8> = (0..9).filter(is_river).collect();
        assert_eq!(rivers.len(), 2, "{rivers:?}");
        assert!((1..=3).contains(&rivers[0]) && (5..=7).contains(&rivers[1]));
    }
    assert_eq!(map(7), map(7));
    assert!((1..10).all(|seed| map(seed) != map(0)));
}

#[test]
fn each_world_has_its_own_land_round_its_own_port() {
    for (id, port, land) in [
        (WorldId::Temperate, PlotId::at(4, 2), [10, 10, 8, 16]),
        (WorldId::Desert, PlotId::at(8, 2), [5, 8, 8, 23]),
        (WorldId::PenalColony, PlotId::at(0, 4), [10, 10, 8, 16]),
        (WorldId::Jungle, PlotId::at(2, 2), [10, 10, 16, 8]),
        (WorldId::Volcanic, PlotId::at(4, 0), [10, 12, 8, 14]),
        (WorldId::IceMoon, PlotId::at(2, 3), [5, 10, 8, 21]),
        (WorldId::AsteroidBelt, PlotId::at(6, 2), [0, 16, 14, 14]),
    ] {
        let world = World::of(id);
        assert_eq!((world.id, world.port()), (id, port));
        let map = world.lay_out(&mut Dice::new(7, 3));
        let kinds = [
            Terrain::Fertile,
            Terrain::Hills,
            Terrain::Mixed,
            Terrain::Flat,
        ];
        let count = |kind| map.iter().filter(|plot| plot.terrain == Some(kind)).count();
        assert_eq!(kinds.map(count), land, "{}", id.name());
        assert_eq!(map[usize::from(port.0)].terrain, None);
        let game = Game::new(Rules::standard(), &world, [Seat::Bot; SEATS], 7);
        assert_eq!(game.view(YOU).colony.world, id);
    }
}

#[test]
fn oases_lie_somewhere_else_on_every_map() {
    for id in [WorldId::Desert, WorldId::Volcanic, WorldId::IceMoon] {
        are_scattered(&World::of(id));
    }
}

fn are_scattered(world: &World) {
    let oases = |seed| -> Vec<u8> {
        let map = world.lay_out(&mut Dice::new(seed, 3));
        let is_oasis = |at: &u8| map[usize::from(*at)].terrain == Some(Terrain::Fertile);
        (0..PLOTS as u8).filter(is_oasis).collect()
    };
    assert_ne!(oases(1), oases(2));
    let columns = |plots: Vec<u8>| plots.into_iter().map(|plot| PlotId(plot).column());
    let mut seen: Vec<_> = (0..20).flat_map(|seed| columns(oases(seed))).collect();
    seen.sort_unstable();
    seen.dedup();
    assert_eq!(seen, (0..9).collect::<Vec<_>>());
}

#[test]
fn a_world_changes_only_the_numbers_it_names() {
    let rules = Rules::standard();
    assert_eq!(rules.on(&World::of(WorldId::Temperate)), rules);
    let desert = rules.on(&World::of(WorldId::Desert));
    let mut expected = rules.clone();
    expected.production.grows = [0, 1, 0, 0];
    assert_eq!(desert, expected);
    let world = World::of(WorldId::PenalColony);
    let penal = rules.on(&world);
    let mut expected = rules;
    expected.turn.human_price = 40;
    expected.unrest.start = 2500;
    expected.standings.escapee = 450;
    assert_eq!(penal, expected);
    let mut restless = Rules::standard();
    restless.unrest.start = 3000;
    assert_eq!(restless.on(&world).unrest.start, 3000, "no less than that");
    for (id, grows, earshot, escapee) in [
        (WorldId::Jungle, [1, 0, 0, 0], Some(1), 660),
        (WorldId::Volcanic, [0, 0, 1, 0], None, 510),
    ] {
        let mut expected = Rules::standard();
        (expected.production.grows, expected.unrest.earshot) = (grows, earshot);
        expected.standings.escapee = escapee;
        assert_eq!(Rules::standard().on(&World::of(id)), expected);
    }
    let mut expected = Rules::standard();
    (expected.production.power, expected.production.warmth) = ([2, 0, 2, 2], Some(1));
    expected.unrest.start = 700;
    let ice = World::of(WorldId::IceMoon);
    assert_eq!(Rules::standard().on(&ice), expected);
    let mut expected = Rules::standard();
    (expected.production.power, expected.production.greenhouse) = ([2, 0, 1, 1], Some(5));
    expected.production.grows = [0, 1, 0, 0];
    expected.standings.escapee = 540;
    let belt = World::of(WorldId::AsteroidBelt);
    assert_eq!(Rules::standard().on(&belt), expected);
}

#[test]
fn a_game_is_played_by_the_rules_of_its_world() {
    let game = |id| Game::new(Rules::standard(), &World::of(id), [Seat::Bot; SEATS], 7);
    let penal = game(WorldId::PenalColony);
    assert_eq!(penal.colony.human_price, 40);
    assert_eq!(penal.secrets.unrest, 2500);
    assert_eq!(game(WorldId::Desert).secrets.unrest, 0);
    let made = |id| {
        let rules = &game(id).rules.production;
        let plot = game(id).colony.plots[0];
        Good::ALL.map(|job| rules.extra(&plot, job, &Edge::default()))
    };
    assert_eq!(made(WorldId::Temperate), [0; 4]);
    assert_eq!(made(WorldId::Desert), [0, 1, 0, 0]);
}

#[test]
fn every_richness_turns_up_somewhere() {
    let world = World::of(WorldId::Temperate);
    let richness = |seed| world.enrich(&mut Dice::new(seed, 6));
    let all: Vec<u8> = (0..20).flat_map(richness).collect();
    assert_eq!(all.len(), 20 * PLOTS);
    for rich in 0..=4 {
        assert!(all.contains(&rich));
    }
    assert!(all.iter().all(|rich| *rich <= 4));
}

#[test]
fn a_plot_is_found_under_its_own_middle_and_at_the_edges() {
    for plot in PlotId::all() {
        assert_eq!(PlotId::under(plot.middle()), plot);
    }
    let under = |x, y| {
        PlotId::under(Position {
            x: x * SUBPIXELS,
            y: y * SUBPIXELS,
        })
    };
    assert_eq!(under(15, 15), PlotId::at(0, 0));
    assert_eq!(under(16, 15), PlotId::at(1, 0));
    assert_eq!(under(VIEW_WIDTH, VIEW_HEIGHT), PlotId::at(8, 4));
    assert_eq!(under(-1, -1), PlotId::at(0, 0));
}

#[test]
fn nobody_is_told_how_rich_a_plot_is_for_nothing() {
    for seat in SeatId::ALL {
        let view = game().view(seat);
        assert!(view.colony.plots.iter().all(|plot| plot.richness.is_none()));
    }
}

#[test]
fn a_world_file_with_a_missing_or_unknown_value_is_an_error() {
    let shipped = include_str!("../../../assets/worlds/temperate.ron");
    for (from, to) in [("hills: 10,", ""), ("hills: 10,", "hills: 10, moons: 2,")] {
        assert!(shipped.contains(from));
        assert!(World::from_ron(&shipped.replace(from, to)).is_err());
    }
}
