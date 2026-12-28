//! The salvage beacon: when it lights up, whom it pays, and when it goes out.

use super::beacon::Salvage;
use super::*;

const PLOT: PlotId = PlotId(3);

/// Your turn with your cat on `at`, its clock running, and a beacon due on
/// [`PLOT`] in the turn of `seat` in so many ticks.
fn due(at: PlotId, seat: SeatId, after: u16) -> Game {
    let mut game = rushing(0);
    your_turn_at(&mut game, Place::Map(at.middle()));
    the_turn(&mut game).clock = Clock::Running(400);
    let plot = PLOT;
    game.secrets.salvage = Some(Salvage { plot, seat, after });
    game
}

#[test]
fn it_lights_up_once_the_clock_of_its_trader_has_run_so_long() {
    let mut game = due(PlotId(0), YOU, 5);
    assert_eq!(idle(&mut game, 5), []);
    assert_eq!(game.view(RIVAL).colony.beacon, None);
    assert_eq!(game.step(&[]), [Event::BeaconLit]);
    assert_eq!(game.view(RIVAL).colony.beacon, Some(PLOT));
    assert_eq!(idle(&mut game, 50), [], "it stays, and only once");

    let mut game = due(PlotId(0), RIVAL, 0);
    idle(&mut game, 50);
    assert_eq!(game.colony.beacon, None, "it is not your turn it waits for");

    let mut game = due(PlotId(0), YOU, 0);
    the_turn(&mut game).clock = Clock::Waiting(20);
    idle(&mut game, 19);
    assert_eq!(game.colony.beacon, None, "the clock has not started");
}

#[test]
fn the_first_cat_on_its_plot_is_paid_and_nobody_after() {
    let mut game = due(PlotId(2), YOU, 0);
    game.step(&[]);
    let before = game.colony.holding(YOU).credits;
    let events = game.step(&[(YOU, Input::Walk(Some(Direction::East)))]);
    assert_eq!(events, [], "not there yet");
    let events = idle(&mut game, 8);
    let paid = Event::Salvaged {
        seat: YOU,
        credits: 100,
    };
    assert_eq!(events, [paid]);
    assert_eq!(game.colony.beacon, None);
    idle(&mut game, 10);
    assert_eq!(game.colony.holding(YOU).credits, before + 100);
}

#[test]
fn it_stays_for_the_next_trader_and_goes_out_with_the_turns() {
    let mut game = due(PlotId(0), YOU, 0);
    game.colony.order = [YOU, RIVAL, SeatId(2), SeatId(3)];
    until(
        &mut game,
        |phase| matches!(phase, Phase::Turn(turn) if turn.seat == SeatId(3)),
    );
    assert_eq!(game.colony.beacon, Some(PLOT));
    until(&mut game, |phase| !matches!(phase, Phase::Turn(_)));
    assert_eq!(game.colony.beacon, None);
}

#[test]
fn one_round_in_three_has_one_on_any_plot_but_the_base_s() {
    let game = rushing(0);
    let (colony, rules) = (&game.colony, &game.rules.beacon);
    let mut dice = Dice::new(1, 13);
    let rolls = (0..3000).filter_map(|_| Salvage::roll(colony, rules, &mut dice));
    let all: Vec<_> = rolls.collect();
    assert!((900..1100).contains(&all.len()), "{}", all.len());
    let has = |plot| all.iter().any(|salvage| salvage.plot == plot);
    assert!(PlotId::all().all(|plot| has(plot) == (plot != colony.port)));
    assert!(all.iter().all(|salvage| salvage.after < rules.within_ticks));
    for seat in SeatId::ALL {
        assert!(all.iter().any(|salvage| salvage.seat == seat));
    }
}
