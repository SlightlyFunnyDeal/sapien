//! The land rush: cursors, claims that come close together, and its end.

use super::*;

/// A land rush with everyone's cursor on the port.
fn rush() -> Game {
    let mut game = game();
    leave_table(&mut game);
    assert!(matches!(game.phase, Phase::LandRush(_)), "{:?}", game.phase);
    game
}

fn state(game: &mut Game) -> &mut LandRush {
    match &mut game.phase {
        Phase::LandRush(rush) => rush,
        other => panic!("{other:?}"),
    }
}

/// Puts a cursor on a plot.
fn point(game: &mut Game, seat: SeatId, plot: PlotId) {
    state(game).cursors[usize::from(seat.0)] = plot;
}

fn claims(events: &[Event]) -> Vec<(SeatId, PlotId)> {
    let claim = |event: &Event| match *event {
        Event::Claimed { seat, plot } => Some((seat, plot)),
        _ => None,
    };
    events.iter().filter_map(claim).collect()
}

const PLOT_A: PlotId = PlotId(0);
const PLOT_B: PlotId = PlotId(10);

const EAST: Input = Input::Walk(Some(Direction::East));
const STOP: Input = Input::Walk(None);

#[test]
fn a_press_moves_one_plot_and_a_held_key_goes_on_to_the_edge() {
    let mut game = rush();
    let pace = u32::from(Rules::standard().rush.step_ticks);
    assert_eq!(state(&mut game).cursors, [PlotId::at(4, 2); SEATS]);
    game.step(&[(YOU, EAST)]);
    let others = [PlotId::at(4, 2); 3];
    assert_eq!(state(&mut game).cursors[0], PlotId::at(5, 2), "at once");
    assert_eq!(state(&mut game).cursors[1..], others, "they stand still");
    idle(&mut game, pace - 1);
    assert_eq!(state(&mut game).cursors[0], PlotId::at(5, 2));
    idle(&mut game, 1);
    assert_eq!(state(&mut game).cursors[0], PlotId::at(6, 2));
    game.step(&[(YOU, STOP)]);
    idle(&mut game, 2 * pace);
    assert_eq!(state(&mut game).cursors[0], PlotId::at(6, 2), "let go");
    game.step(&[(YOU, Input::Walk(Some(Direction::SouthEast)))]);
    idle(&mut game, 4 * pace);
    assert_eq!(state(&mut game).cursors[0], PlotId::at(8, 4));
    game.step(&[(YOU, Input::Walk(Some(Direction::NorthWest)))]);
    idle(&mut game, 9 * pace);
    assert_eq!(state(&mut game).cursors[0], PlotId::at(0, 0));
}

#[test]
fn every_tap_counts_however_short_and_a_second_key_moves_its_own_axis() {
    let mut game = rush();
    game.step(&[(YOU, EAST), (YOU, STOP)]);
    assert_eq!(state(&mut game).cursors[0], PlotId::at(5, 2));
    // Up again and down again between two ticks.
    game.step(&[(YOU, EAST)]);
    game.step(&[(YOU, STOP), (YOU, EAST)]);
    assert_eq!(state(&mut game).cursors[0], PlotId::at(7, 2));
    // Up joins right, and lets go first: one plot up, none more right.
    game.step(&[(YOU, Input::Walk(Some(Direction::NorthEast)))]);
    assert_eq!(state(&mut game).cursors[0], PlotId::at(7, 1));
    game.step(&[(YOU, EAST)]);
    assert_eq!(state(&mut game).cursors[0], PlotId::at(7, 1));
    // However many a tick brings, it moves one plot.
    let west = Input::Walk(Some(Direction::West));
    game.step(&[(YOU, STOP), (YOU, west)].repeat(3));
    assert_eq!(state(&mut game).cursors[0], PlotId::at(6, 1));
}

#[test]
fn a_claim_is_for_the_plot_in_sight_and_a_key_held_from_before_waits() {
    let mut game = rush();
    let pace = u32::from(Rules::standard().rush.step_ticks);
    game.step(&[(YOU, EAST)]);
    idle(&mut game, pace - 1);
    game.step(&[(YOU, Input::Act)]);
    let claim = state(&mut game).claims[0].unwrap();
    assert_eq!(claim.plot, PlotId::at(5, 2), "not the one it would reach");

    let mut game = super::game();
    game.step(&[(YOU, Input::Act)]);
    game.step(&[(YOU, EAST)]);
    game.step(&[(YOU, Input::Act)]);
    game.step(&[]);
    assert_eq!(state(&mut game).cursors[0], PlotId::at(4, 2));
    idle(&mut game, pace);
    assert_eq!(state(&mut game).cursors[0], PlotId::at(5, 2));
}

#[test]
fn a_claim_is_settled_after_half_a_second() {
    let mut game = rush();
    point(&mut game, YOU, PLOT_A);
    let events = game.step(&[(YOU, Input::Act)]);
    assert_eq!(claims(&events), []);
    let wait = u32::from(Rules::standard().rush.claim_ticks);
    let events = idle(&mut game, wait - 2);
    assert_eq!(claims(&events), []);
    assert_eq!(game.colony.plot(PLOT_A).owner, None);
    let events = idle(&mut game, 1);
    assert_eq!(claims(&events), [(YOU, PLOT_A)]);
    assert_eq!(game.colony.plot(PLOT_A).owner, Some(YOU));
    // One plot each, and the cursor is done.
    let cursor = state(&mut game).cursors[0];
    game.step(&[(YOU, EAST)]);
    assert_eq!(state(&mut game).cursors[0], cursor);
    point(&mut game, YOU, PLOT_B);
    game.step(&[(YOU, Input::Act)]);
    assert_eq!(claims(&idle(&mut game, 20)), []);
}

#[test]
fn claims_within_the_window_are_level_and_the_lowest_standing_wins() {
    let mut game = rush();
    game.colony.order = [3, 2, 1, 0].map(SeatId);
    let (first, last) = (YOU, SeatId(3));
    point(&mut game, first, PLOT_A);
    point(&mut game, last, PLOT_A);
    game.step(&[(first, Input::Act)]);
    idle(&mut game, 7);
    game.step(&[(last, Input::Act)]);
    let events = idle(&mut game, 1);
    assert_eq!(claims(&events), [(last, PLOT_A)], "settled with the first");
    let refusal = Refusal::Taken;
    let refused = Event::Refused {
        seat: first,
        refusal,
    };
    assert!(events.contains(&refused));
    // Too late for this plot, and free to claim another.
    let events = game.step(&[(first, Input::Act)]);
    assert!(events.contains(&refused));
    point(&mut game, first, PLOT_B);
    game.step(&[(first, Input::Act)]);
    assert_eq!(claims(&idle(&mut game, 9)), [(first, PLOT_B)]);
}

#[test]
fn a_claim_waiting_keeps_its_trader_from_another() {
    let mut game = rush();
    point(&mut game, YOU, PLOT_A);
    game.step(&[(YOU, Input::Act)]);
    point(&mut game, YOU, PLOT_B);
    game.step(&[(YOU, Input::Act)]);
    assert_eq!(claims(&idle(&mut game, 20)), [(YOU, PLOT_A)]);
}

#[test]
fn the_port_can_not_be_claimed() {
    let mut game = rush();
    let events = game.step(&[(YOU, Input::Act)]);
    let refusal = Refusal::Taken;
    assert_eq!(events, [Event::Refused { seat: YOU, refusal }]);
    assert_eq!(state(&mut game).claims, [None; SEATS]);
}

#[test]
fn it_ends_when_everyone_has_a_plot_or_time_is_up() {
    let mut game = rush();
    for (seat, plot) in SeatId::ALL.into_iter().zip([0, 1, 2, 3].map(PlotId)) {
        point(&mut game, seat, plot);
        game.step(&[(seat, Input::Act)]);
    }
    idle(&mut game, 12);
    assert!(matches!(game.phase, Phase::Turn(_)));

    let mut game = rush();
    let ticks = u32::from(Rules::standard().rush.ticks);
    idle(&mut game, ticks - 2);
    point(&mut game, YOU, PLOT_A);
    let events = game.step(&[(YOU, Input::Act)]);
    assert_eq!(claims(&events), []);
    let events = idle(&mut game, 1);
    assert_eq!(claims(&events), [(YOU, PLOT_A)], "settled when time is up");
    assert!(matches!(game.phase, Phase::Turn(_)));
}

#[test]
fn it_ends_with_the_last_free_plot_and_is_skipped_without_one() {
    let mut game = rush();
    let free: Vec<_> = PlotId::all()
        .filter(|plot| game.colony.plot(*plot).is_free())
        .collect();
    for plot in &free[1..] {
        game.colony.plot_mut(*plot).owner = Some(RIVAL);
    }
    point(&mut game, YOU, free[0]);
    game.step(&[(YOU, Input::Act)]);
    idle(&mut game, 10);
    assert!(matches!(game.phase, Phase::Turn(_)));
    until(&mut game, |phase| matches!(phase, Phase::Standings { .. }));
    game.step(&[(YOU, Input::Act)]);
    assert!(matches!(game.phase, Phase::Turn(_)), "{:?}", game.phase);
}
