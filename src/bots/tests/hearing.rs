//! Bots where whispers carry only so far.

use super::land::{a_turn, colony};
use super::*;
use crate::sim::{Clock, Place, Plotting};

/// What this bot does on its turn with its cat in the middle of a plot, where it hears
/// that whoever works on `heard` is incited. Seat 2 has a human at work on `near` and
/// on `far`, and nobody else has any.
fn wish(bot: &mut Bot, at: PlotId, (near, far): (PlotId, PlotId), heard: bool) -> Input {
    let mut turn = a_turn();
    (turn.place, turn.clock) = (Place::Map(at.middle()), Clock::Running(800));
    let mut view = game(7).view(BOT);
    (view.colony, view.phase) = (colony(), Phase::Turn(turn));
    for plot in [near, far] {
        let mut human = Worker::new(Good::Power);
        if heard && plot == near {
            human.plotting = Plotting::Incited;
        }
        let plot = &mut view.colony.plots[usize::from(plot.0)];
        (plot.owner, plot.human) = (Some(SeatId(2)), Some(human));
    }
    bot.wish(&view)
}

#[test]
fn an_agitator_does_not_come_back_to_whom_it_found_incited() {
    let plots = (PlotId::at(0, 0), PlotId::at(8, 0));
    let walks = |way| Input::Walk(Some(way));
    let mut bot = Bot::new(Temper::Agitator, BOT, &Rules::standard(), 7);
    let away = PlotId::at(2, 0);
    assert_eq!(
        wish(&mut bot, away, plots, false),
        walks(Direction::West),
        "to the nearer one"
    );
    let beside = PlotId::at(1, 0);
    assert_eq!(wish(&mut bot, beside, plots, true), walks(Direction::East));
    assert_eq!(
        wish(&mut bot, away, plots, false),
        walks(Direction::East),
        "it can't hear them from here, and knows"
    );
    // By its next turn somebody may have seen to them.
    bot.wish(&game(7).view(BOT));
    assert_eq!(wish(&mut bot, away, plots, false), walks(Direction::West));
}
