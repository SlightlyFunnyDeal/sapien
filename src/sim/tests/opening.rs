//! How a game opens: the traders' cats, and the ship landing and leaving.

use super::*;

/// A game with these seats, on the way down.
pub(super) fn landing(seats: [Seat; SEATS]) -> Game {
    Game::new(Rules::standard(), &World::of(WorldId::Temperate), seats, 7)
}

#[test]
fn a_game_opens_with_the_landing_and_a_lone_person_may_skip_it() {
    let mut alone = landing([PERSON, Seat::Bot, Seat::Bot, Seat::Bot]);
    assert!(matches!(alone.phase, Phase::Arrival(_)));
    alone.step(&[(YOU, Input::Act)]);
    assert!(
        matches!(alone.phase, Phase::Standings { .. }),
        "{:?}",
        alone.phase
    );

    let mut two = landing([PERSON, Seat::Bot, PERSON, Seat::Bot]);
    two.step(&[(YOU, Input::Act)]);
    assert!(
        matches!(two.phase, Phase::Arrival(_)),
        "nobody skips for others"
    );
    let rules = Rules::standard().opening;
    let ticks = rules.flight_ticks + rules.walk_ticks;
    for _ in 1..ticks {
        two.step(&[]);
    }
    assert!(
        matches!(two.phase, Phase::Standings { .. }),
        "{:?}",
        two.phase
    );
}

#[test]
fn bots_take_the_suits_nobody_chose_and_a_race_by_the_seed() {
    let blue = Cat {
        race: Race::Siamese,
        suit: Suit::Blue,
    };
    let seats = [Seat::Bot, Seat::Person(blue), Seat::Bot, Seat::Bot];
    let cats = |seed| {
        Game::new(
            Rules::standard(),
            &World::of(WorldId::Temperate),
            seats,
            seed,
        )
        .colony
        .cats
    };
    let suits = cats(7).map(|cat| cat.suit);
    assert_eq!(suits, [Suit::Red, Suit::Blue, Suit::Green, Suit::Purple]);
    assert_eq!(cats(7)[1], blue);
    assert_eq!(cats(7), cats(7));
    let races = (0..20).map(|seed| cats(seed)[0].race);
    let mut races: Vec<_> = races.collect();
    races.dedup();
    assert!(races.len() > 3, "{races:?}");
    let view = landing(seats).view(SeatId(3));
    assert_eq!(view.colony.cats, cats(7));
}
