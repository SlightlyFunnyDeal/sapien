//! Soup: who has some as a round opens, and what it does.

use super::*;
use crate::sim::uprising::Uprising;

/// Opens the next round on humans who took the last one like this, and returns what
/// happened.
fn open(game: &mut Game, mood: Mood) -> Vec<Event> {
    game.colony.mood = mood;
    let mut events = Vec::new();
    game.phase = game.open_round(&mut events);
    events
}

/// Puts four humans of a trader's to work, in the order of their plots.
fn four(game: &mut Game, seat: SeatId) -> [PlotId; 4] {
    [(); 4].map(|()| own(game, seat, Terrain::Flat, Some(Good::Power)))
}

const fn nepeta(game: &mut Game, seat: SeatId) -> &mut i32 {
    &mut game.colony.holdings[seat.0 as usize].stock[Good::Nepeta as usize]
}

/// Which of these humans had soup.
fn fed(game: &Game, plots: [PlotId; 4]) -> [bool; 4] {
    plots.map(|plot| {
        let human = game.colony.plot(plot).human;
        human.is_some_and(|human| human.had_soup)
    })
}

const fn had(units: i32) -> Event {
    Event::Fed { seat: YOU, units }
}

#[test]
fn a_unit_each_goes_to_who_plots_first_and_then_by_the_plots() {
    for (stock, expected, left) in [
        (0, [false; 4], 0),
        (1, [false, false, true, false], 0),
        (3, [true, false, true, true], 0),
        (9, [true; 4], 5),
    ] {
        let mut game = rushing(3000);
        let (yours, others) = (four(&mut game, YOU), four(&mut game, RIVAL));
        worker(&mut game, yours[2]).plotting = Plotting::Yes;
        worker(&mut game, yours[3]).plotting = Plotting::Incited;
        *nepeta(&mut game, YOU) = stock;
        let events = open(&mut game, Mood::Uneasy);
        assert_eq!(fed(&game, yours), expected, "{stock}");
        assert_eq!(fed(&game, others), [false; 4], "they had no Nepeta");
        assert_eq!(*nepeta(&mut game, YOU), left);
        let units = stock - left;
        assert_eq!(events, Vec::from_iter((units > 0).then(|| had(units))));
        assert_eq!(game.secrets.unrest, 3000 - units * 50);
        for (plot, had_some) in yours.into_iter().zip(expected).skip(2) {
            assert_eq!(game.colony.plot(plot).is_plotting(), !had_some);
        }
    }
}

#[test]
fn it_is_for_one_round_and_nobody_has_any_in_a_calm_colony() {
    let mut game = rushing(0);
    let yours = four(&mut game, YOU);
    *nepeta(&mut game, YOU) = 9;
    open(&mut game, Mood::Furious);
    assert_eq!(fed(&game, yours), [true; 4]);
    assert_eq!(open(&mut game, Mood::Calm), []);
    assert_eq!(
        (fed(&game, yours), *nepeta(&mut game, YOU)),
        ([false; 4], 5)
    );
}

#[test]
fn whoever_worked_late_gets_none_and_counts_for_no_need() {
    let mut game = rushing(3000);
    let yours = four(&mut game, YOU);
    for plot in &yours[..2] {
        worker(&mut game, *plot).is_overworked = true;
    }
    worker(&mut game, yours[0]).plotting = Plotting::Yes;
    *nepeta(&mut game, YOU) = 9;
    game.colony.mood = Mood::Uneasy;
    assert_eq!(game.colony.soup(YOU, &game.rules), 2);
    assert_eq!(open(&mut game, Mood::Uneasy), [had(2)]);
    assert_eq!(fed(&game, yours), [false, false, true, true]);
    assert_eq!(*nepeta(&mut game, YOU), 7);
    assert!(game.colony.plot(yours[0]).is_plotting());
}

#[test]
fn an_auction_counts_it_as_need_while_they_whisper_and_there_is_a_next_round() {
    let mut game = rushing(0);
    four(&mut game, YOU);
    let mut need = |mood, round| {
        (game.colony.mood, game.colony.round) = (mood, round);
        let market = Market::open(Good::Nepeta, &game.colony, &game.rules);
        market.traders.map(|trader| trader.need)
    };
    assert_eq!(need(Mood::Calm, 3), [0; 4]);
    assert_eq!(need(Mood::Uneasy, 8), [4, 0, 0, 0]);
    assert_eq!(need(Mood::Furious, 9), [0; 4], "it is the last one");
}

#[test]
fn whoever_had_some_plots_only_for_a_rival_and_stays_when_the_others_rise() {
    let mut game = rushing(5000);
    game.rules.unrest.plotting = 10_000;
    game.rules.uprising.per_point = 0;
    let (yours, others) = (four(&mut game, YOU), four(&mut game, RIVAL));
    *nepeta(&mut game, YOU) = 3;
    open(&mut game, Mood::Uneasy);
    until(&mut game, |phase| matches!(phase, Phase::Turn(_)));
    let plots =
        |game: &Game, plots: [PlotId; 4]| plots.map(|it| game.colony.plot(it).is_plotting());
    assert_eq!(plots(&game, yours), [false, false, false, true]);
    assert_eq!(plots(&game, others), [true; 4]);

    your_turn_at(&mut game, Place::Map(others[0].middle()));
    worker(&mut game, others[0]).had_soup = true;
    worker(&mut game, others[0]).plotting = Plotting::No;
    game.step(&[(YOU, Input::Incite)]);
    assert!(game.colony.plot(others[0]).is_incited());

    // Half of the four who had none: one of yours and three of the rival's.
    let dice = &mut game.chance.uprising;
    let rose = Uprising::new(&mut game.colony, &game.rules.uprising, dice).unwrap();
    assert_eq!(rose.loose.len(), 2);
    for plot in [yours[0], yours[1], yours[2], others[0]] {
        assert!(game.colony.plot(plot).human.is_some(), "{plot:?}");
    }
}

#[test]
fn it_goes_along_with_who_is_moved() {
    let mut game = rushing(0);
    let yours = four(&mut game, YOU);
    let free = own(&mut game, YOU, Terrain::Flat, None);
    worker(&mut game, yours[0]).had_soup = true;
    for plot in [yours[0], free] {
        your_turn_with(&mut game, plot);
        game.step(&[(YOU, Input::Act)]);
    }
    assert!(worker(&mut game, free).had_soup);
    // And nobody who takes their place has any of it.
    for plot in [yours[1], yours[0]] {
        your_turn_with(&mut game, plot);
        game.step(&[(YOU, Input::Act)]);
    }
    assert!(!worker(&mut game, yours[0]).had_soup);
}

/// Your turn on a plot, with whom you have with you.
fn your_turn_with(game: &mut Game, plot: PlotId) {
    let hands = game.phase.turn().map_or(Hands::Empty, |turn| turn.hands);
    your_turn_at(game, Place::Map(plot.middle()));
    the_turn(game).hands = hands;
}
