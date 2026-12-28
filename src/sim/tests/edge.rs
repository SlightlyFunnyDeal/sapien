//! What each race is good at.

use super::*;

/// A game in its first land rush with every edge in, where you are of this race
/// and nobody else has an edge.
fn as_race(race: Race) -> Game {
    let mut game = rushing(0);
    game.rules.races = Rules::standard().races;
    for cat in &mut game.colony.cats {
        cat.race = Race::Stray;
    }
    game.colony.cats[0].race = race;
    game
}

/// Credits each race opens a game with.
fn purse(race: Race) -> i32 {
    let seat = Seat::Person(Cat {
        race,
        suit: Suit::Red,
    });
    super::opening::landing([seat; SEATS])
        .colony
        .holding(YOU)
        .credits
}

#[test]
fn a_persian_starts_rich_and_a_stray_poor() {
    for race in Race::ALL {
        let credits = match race {
            Race::Persian => 1100,
            Race::Stray => 425,
            _ => 700,
        };
        assert_eq!(purse(race), credits, "{race:?}");
    }
}

#[test]
fn a_persian_walks_slower_in_the_base_and_on_the_map() {
    let start = Position {
        x: 40 * SUBPIXELS,
        y: CORRIDOR_WAY,
    };
    let walked = |race, place: fn(Position) -> Place| {
        let mut game = as_race(race);
        your_turn_at(&mut game, place(start));
        game.step(&[(YOU, Input::Walk(Some(Direction::East)))]);
        let (Place::Port(at) | Place::Map(at)) = the_turn(&mut game).place;
        at.x - start.x
    };
    for place in [Place::Port, Place::Map] {
        assert_eq!(walked(Race::Void, place), 461);
        assert_eq!(walked(Race::Persian, place), 368);
    }
}

#[test]
fn miners_and_sun_priests_get_one_more_from_their_plots() {
    let made = |race, job| {
        let mut game = before(0);
        game.rules.races = Rules::standard().races;
        game.colony.cats = [Cat::default(); SEATS];
        game.colony.cats[0].race = race;
        let yours = own(&mut game, YOU, Terrain::Mixed, Some(job));
        let theirs = own(&mut game, RIVAL, Terrain::Mixed, Some(job));
        for plot in [yours, theirs] {
            game.secrets.richness[usize::from(plot.0)] = 2;
        }
        let made = made(&mut game, &[yours, theirs]);
        assert_eq!(made[1], 2, "a rival has nothing of it");
        made[0]
    };
    let all = |race| Good::ALL.map(|job| made(race, job));
    assert_eq!(all(Race::MaineCoon), [2, 2, 3, 3]);
    assert_eq!(all(Race::Sphynx), [2, 3, 2, 2]);
    assert_eq!(all(Race::Stray), [2; 4]);
}

#[test]
fn a_banker_is_paid_as_a_round_opens_and_only_so_much() {
    for (race, credits, paid) in [
        (Race::Tuxedo, 700, 35),
        (Race::Tuxedo, 2000, 75),
        (Race::Tuxedo, 19, 0),
        (Race::Tuxedo, 0, 0),
        (Race::Void, 700, 0),
    ] {
        let mut game = as_race(race);
        until(&mut game, |phase| matches!(phase, Phase::Standings { .. }));
        game.colony.holding_mut(YOU).credits = credits;
        let events = game.step(&[(YOU, Input::Act)]);
        assert_eq!(game.colony.holding(YOU).credits, credits + paid);
        let told = Event::Interest {
            seat: YOU,
            credits: paid,
        };
        assert_eq!(events.contains(&told), paid > 0, "{events:?}");
    }
}

#[test]
fn nobody_is_paid_before_the_first_round() {
    let seats = [Seat::Person(Cat {
        race: Race::Tuxedo,
        suit: Suit::Red,
    }); SEATS];
    let mut game = super::opening::landing(seats);
    let events = until(&mut game, |phase| matches!(phase, Phase::LandRush(_)));
    let is_paid = |event: &Event| matches!(event, Event::Interest { .. });
    assert!(!events.iter().any(is_paid), "{events:?}");
}

#[test]
fn a_calico_pays_less_for_an_outfit_and_nothing_for_the_next() {
    let paid = |race, credits, jobs: [Option<Good>; 2]| {
        let mut game = as_race(race);
        let at = Room::Outfitter(jobs[1].unwrap()).floor().middle();
        your_turn_at(&mut game, Place::Port(at));
        the_turn(&mut game).hands = Hands::human(jobs[0], 0);
        game.colony.holding_mut(YOU).credits = credits;
        let events = game.step(&[(YOU, Input::Act)]);
        let is_done = events.contains(&did(Deed::Equip(jobs[1].unwrap())));
        is_done.then(|| credits - game.colony.holding(YOU).credits)
    };
    let (first, next) = (
        [None, Some(Good::Alloy)],
        [Some(Good::Power), Some(Good::Alloy)],
    );
    assert_eq!(paid(Race::Calico, 100, first), Some(10));
    assert_eq!(paid(Race::Calico, 9, first), None);
    assert_eq!(paid(Race::Calico, 0, next), Some(0));
    assert_eq!(paid(Race::Void, 100, first), Some(25));
    assert_eq!(paid(Race::Void, 100, next), Some(25));
}

/// A game with every edge in, where these seats are Orange.
fn minds(seats: &[usize]) -> Game {
    let mut game = as_race(Race::Stray);
    for seat in seats {
        game.colony.cats[*seat].race = Race::Orange;
    }
    game.chance.mind = Dice::new(7, 14);
    game
}

/// Who has the shared mind in each of 200 rounds.
fn lent(seats: &[usize]) -> Vec<Option<SeatId>> {
    let mut game = minds(seats);
    let mut lend = || game.colony.lend_mind(&game.rules, &mut game.chance.mind);
    (0..200).map(|_| lend()).collect()
}

#[test]
fn one_orange_at_most_has_the_mind_in_one_round_of_four() {
    for seats in [&[0][..], &[1, 3], &[0, 1, 2, 3]] {
        let lent = lent(seats);
        let count = |seat: usize| {
            let theirs = Some(SeatId(seat as u8));
            lent.iter().filter(|it| **it == theirs).count()
        };
        let counts: Vec<_> = (0..SEATS).map(count).collect();
        let all: usize = counts.iter().sum();
        assert!((30..70).contains(&all), "{all} of 200 for {seats:?}");
        for (seat, count) in counts.into_iter().enumerate() {
            assert_eq!(count > 0, seats.contains(&seat), "seat {seat}");
        }
    }
    assert!(lent(&[]).iter().all(Option::is_none));
}

#[test]
fn the_mind_makes_a_turn_longer_and_tells_its_trader_alone_the_unrest() {
    for (is_unfed, ticks) in [(false, 1350), (true, 750)] {
        let mut game = minds(&[0, 1]);
        game.rules.incidents.chance = 0;
        game.secrets.unrest = 2_399;
        game.colony.order = [YOU, RIVAL, SeatId(2), SeatId(3)];
        game.colony.holding_mut(YOU).is_unfed = is_unfed;
        game.secrets.mind = Some(YOU);
        until(&mut game, |phase| matches!(phase, Phase::Turn(_)));
        assert!(the_turn(&mut game).reading > 0, "there is a box to read");
        let told = SeatId::ALL.map(|seat| game.view(seat).phase.turn().unwrap().mind);
        assert_eq!(told, [Some(23), None, None, None]);
        assert_eq!(the_turn(&mut game).ticks, ticks);
        until(
            &mut game,
            |phase| matches!(phase, Phase::Turn(turn) if turn.seat == RIVAL),
        );
        let turn = the_turn(&mut game);
        assert_eq!((turn.ticks, turn.mind), (900, None), "it is one trader's");
    }
}

#[test]
fn the_mind_is_lent_anew_each_round() {
    let mut game = minds(&[0, 1, 2, 3]);
    let mut seen = Vec::new();
    for _ in 0..8 {
        until(&mut game, |phase| matches!(phase, Phase::Standings { .. }));
        game.step(&[(YOU, Input::Act)]);
        seen.push(game.secrets.mind);
    }
    assert!(seen.contains(&None) && seen.iter().any(Option::is_some));
}
