//! A campaign: how a game goes from world to world, and what it adds up.

use super::*;

/// The rules for a campaign whose worlds are over after a round.
fn short() -> Rules {
    let campaign = even().played(Difficulty::Standard, Mode::Campaign);
    Rules {
        rounds: 1,
        ..campaign
    }
}

fn campaign(rules: Rules, seed: u64) -> Game {
    let seats = [PERSON, Seat::Bot, Seat::Bot, Seat::Bot];
    Game::new(rules, &World::of(WorldId::Desert), seats, seed)
}

/// Plays on, pressing on through everything there is to read, until `is_there`.
fn press_on(game: &mut Game, is_there: impl Fn(&Game) -> bool) {
    for _ in 0..40_000 {
        if is_there(game) {
            return;
        }
        assert_ne!(game.phase, Phase::Over, "it never came to that");
        let is_read = game.phase.left_to_read().is_some();
        let keys = [(YOU, Input::Act)];
        game.step(if is_read { &keys } else { &[] });
    }
    panic!("it never came to that: {:?}", game.phase);
}

/// Whether the last table of the world that is on is up.
fn is_done(game: &Game) -> bool {
    game.journey.next.is_some() && matches!(game.phase, Phase::Standings { .. })
}

#[test]
fn a_campaign_changes_only_the_numbers_it_names() {
    let rules = Rules::standard();
    let mut expected = rules.clone();
    let changes = &rules.modes.campaign;
    expected.worlds = 3;
    expected.standings.escapee = rules.standings.escapee / 100 * u16::from(changes.escapee);
    assert_eq!(rules.played(Difficulty::Standard, Mode::Campaign), expected);
}

#[test]
fn it_goes_to_three_worlds_and_each_begins_afresh() {
    let mut game = campaign(short(), 7);
    let mut worlds = vec![];
    for number in 1..=3 {
        assert_eq!(game.journey.done.len(), number - 1);
        assert_eq!(game.colony.round, 0);
        assert!(matches!(game.phase, Phase::Arrival(_)));
        worlds.push(game.colony.world);
        let world = World::of(game.colony.world);
        assert_eq!(game.rules, short().on(&world), "by the rules there");
        for holding in &game.colony.holdings {
            assert_eq!(holding.credits, 700);
        }
        assert!(game.colony.plots.iter().all(|plot| plot.owner.is_none()));
        assert_eq!(game.secrets.unrest, game.rules.unrest.start);
        game.colony.holding_mut(RIVAL).credits += 5000;
        if number < 3 {
            press_on(&mut game, is_done);
            let next = game.journey.next;
            assert!(!worlds.contains(&next.unwrap()), "{next:?} in {worlds:?}");
            press_on(&mut game, |game| matches!(game.phase, Phase::Departure(_)));
            assert_eq!(game.colony.world, worlds[number - 1], "it leaves from here");
            press_on(&mut game, |game| matches!(game.phase, Phase::Arrival(_)));
            assert_eq!((Some(game.colony.world), game.journey.next), (next, None));
        }
    }
    press_on(&mut game, |game| game.phase == Phase::Over);
    let done: Vec<_> = game.journey.done.iter().map(|it| it.world).collect();
    assert_eq!(done, worlds);
    assert_eq!(worlds[0], WorldId::Desert);
}

#[test]
fn after_landing_the_table_is_up_again_and_the_ship_leaves_for_the_land_rush() {
    let mut game = campaign(short(), 7);
    press_on(&mut game, is_done);
    press_on(&mut game, |game| matches!(game.phase, Phase::Arrival(_)));
    let mut phases = vec![];
    press_on(&mut game, |game| {
        matches!(game.phase, Phase::Standings { .. })
    });
    phases.push(game.colony.round);
    press_on(&mut game, |game| matches!(game.phase, Phase::Departure(_)));
    phases.push(game.colony.round);
    press_on(&mut game, |game| matches!(game.phase, Phase::LandRush(_)));
    phases.push(game.colony.round);
    assert_eq!(phases, [0, 0, 1]);
}

#[test]
fn the_worlds_come_by_chance_and_the_same_from_the_same_seed() {
    let worlds = |seed| {
        let mut game = campaign(short(), seed);
        press_on(&mut game, |game| game.phase == Phase::Over);
        game.journey
            .done
            .iter()
            .map(|it| it.world)
            .collect::<Vec<_>>()
    };
    let all: Vec<_> = (0..12).map(worlds).collect();
    assert_eq!(all[3], worlds(3));
    for world in WorldId::ALL {
        let is_there = all.iter().any(|worlds| worlds.contains(&world));
        assert!(is_there, "{world:?}");
    }
}

#[test]
fn whoever_comes_to_the_most_on_all_worlds_together_wins() {
    let mut game = campaign(short(), 7);
    let mut sums = [0; SEATS];
    for number in 0..3 {
        press_on(&mut game, |game| game.colony.round == 1);
        // First in one world, and by less in the next two.
        let more = if number == 0 {
            [9000, 0, 0, 0]
        } else {
            [0, 4600, 0, 0]
        };
        for (holding, more) in game.colony.holdings.iter_mut().zip(more) {
            holding.credits += more;
        }
        press_on(&mut game, |game| game.journey.done.len() == number + 1);
        let done = game.journey.done[number];
        for ((sum, standing), seat) in sums.iter_mut().zip(done.standings).zip(SeatId::ALL) {
            assert_eq!(standing, game.colony.holding(seat).standing);
            *sum += standing;
        }
        if number < 2 {
            press_on(&mut game, |game| matches!(game.phase, Phase::Arrival(_)));
        }
    }
    let view = game.view(YOU);
    assert_eq!(
        (view.phase.clone(), view.journey.totals()),
        (Phase::Over, sums)
    );
    assert_eq!(view.leaders()[..2], [RIVAL, YOU]);
    let turned = view.turned_to(RIVAL);
    assert_eq!(turned.leaders()[0], SeatId(0), "from the winner's seat");
}

#[test]
fn of_two_who_are_level_over_all_worlds_the_lower_seat_comes_first() {
    let mut game = campaign(short(), 7);
    let level = Done {
        world: WorldId::Desert,
        standings: [500, 700, 700, 100],
    };
    game.journey.done = vec![level];
    let expected = [1, 2, 0, 3].map(SeatId);
    assert_eq!(game.view(YOU).leaders(), expected);
    let turned = game.view(SeatId(2)).turned_to(SeatId(2));
    let seats = turned.leaders().map(|seat| (seat.0 + 2) % 4);
    assert_eq!(seats, [1, 2, 0, 3]);
}

#[test]
fn what_the_humans_get_away_with_counts_at_the_prices_of_each_world() {
    let mut game = campaign(short(), 7);
    let mut expected = 0;
    for number in 0..3 {
        press_on(&mut game, |game| matches!(game.phase, Phase::Auction(_)));
        game.secrets.loot.escaped = 1;
        game.secrets.loot.stock = [0, 0, 2, 0];
        press_on(&mut game, |game| game.journey.done.len() == number + 1);
        expected += 2 * game.colony.prices[Good::Alloy as usize];
        expected += i32::from(game.rules.standings.escapee);
        if number < 2 {
            assert_eq!(game.view(YOU).humans, None, "nobody hears of it yet");
            press_on(&mut game, |game| matches!(game.phase, Phase::Arrival(_)));
            assert_eq!(game.secrets.loot.escaped, 0);
        }
    }
    let humans = game.view(YOU).humans.unwrap();
    assert_eq!((humans.escaped, humans.taken), (3, 6));
    assert_eq!(humans.worth.total(), expected);
}

#[test]
fn a_usual_game_ends_after_its_world() {
    let mut game = campaign(
        Rules {
            rounds: 1,
            ..even()
        },
        7,
    );
    press_on(&mut game, |game| game.phase == Phase::Over);
    assert_eq!((game.journey.done.len(), game.journey.next), (1, None));
}
