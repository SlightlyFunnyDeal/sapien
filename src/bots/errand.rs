//! A bot's turn: survey a plot that might be rich, buy a human for each plot
//! that has none, equip it and place it, send one on the wrong job back for
//! another, incite a rival's, stop who plots and have who pays work late, and
//! spend what time is left at the Milk Bar.
//!
//! What it does next follows from where its cat is and what it has with it. It
//! remembers nothing but whom it found incited already.

use crate::sim::{
    CORRIDOR, CORRIDOR_WAY, Direction, Doors, Good, Hands, Input, Place, PlotId, Position, Room,
    Turn,
};

use super::land::Eye;
use super::walk::towards;

/// Where a bot is going.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Goal {
    Room(Room),
    Plot(PlotId),
    /// A plot, and what it does there other than [`Input::Act`].
    Chore(PlotId, Input),
}

/// What it does with this tick.
pub(in crate::bots) fn input(turn: &Turn, eye: &Eye) -> Input {
    let port = eye.colony.port;
    let goal = goal(turn, eye);
    let way = match (goal, turn.place) {
        (Goal::Room(room), Place::Port(at)) => way_into(room, at, eye.rules.walk_speed),
        (Goal::Plot(plot) | Goal::Chore(plot, _), Place::Port(at)) => Some(way_out(at, plot, port)),
        // The base's plot is the way in.
        (Goal::Room(_), Place::Map(at)) => towards(at, port.middle(), eye.rules.walk_speed),
        (Goal::Plot(plot) | Goal::Chore(plot, _), Place::Map(at)) => way_to(plot, at, eye),
    };
    let key = match goal {
        Goal::Chore(_, input) => input,
        Goal::Room(_) | Goal::Plot(_) => Input::Act,
    };
    way.map_or(key, |way| Input::Walk(Some(way)))
}

fn goal(turn: &Turn, eye: &Eye) -> Goal {
    match turn.hands {
        Hands::Empty => errand(turn, eye),
        Hands::Human { job: None, .. } => outfitter(eye),
        Hands::Human {
            job: Some(job),
            upgrades,
            ..
        } => {
            let goal = placing(job, turn, eye);
            let has_time = turn.left() >= eye.rules.bots.trip_ticks;
            let goes = has_time && matches!(goal, Goal::Plot(_));
            let gain = || eye.upgrade_gain((job, upgrades), eye.rounds_left() + 1, alloy(eye));
            goes.then(gain)
                .flatten()
                .map_or(goal, |_| Goal::Room(Room::Vet))
        }
        Hands::Survey => eye.unsurveyed().map_or(BAR, Goal::Plot),
    }
}

/// Where a turn ends.
const BAR: Goal = Goal::Room(Room::MilkBar);

/// What it sets out to do with nothing in hand.
fn errand(turn: &Turn, eye: &Eye) -> Goal {
    let rules = eye.rules;
    let credits = eye.colony.holding(eye.seat).credits;
    let has_trips = |trips: u16| turn.left() >= trips * rules.bots.trip_ticks;
    if has_trips(2)
        && let Some(plot) = eye.buried()
    {
        return Goal::Plot(plot);
    }
    let survey = i32::from(rules.turn.survey_price);
    // A survey only pays with a human sent after it.
    let can_survey = eye.rounds_left() > 0 && credits >= survey + eye.human_cost();
    if can_survey && has_trips(2) && eye.unsurveyed().is_some() {
        return Goal::Room(Room::Survey);
    }
    if eye.waiting().next().is_some() {
        let can_buy = eye.colony.depot > 0 && credits >= eye.human_cost();
        let goes = can_buy && has_trips(1) && eye.pays_back();
        return if goes {
            Goal::Room(Room::Depot)
        } else {
            chore(turn, eye)
        };
    }
    let can_retrain = eye.rounds_left() > 0 && can_outfit(eye) && has_trips(2);
    let misplaced = can_retrain.then(|| eye.misplaced());
    let patient = || {
        let next = || eye.next_patient(eye.rounds_left() + 1, alloy(eye));
        has_trips(2).then(next).flatten()
    };
    let moves = misplaced.flatten().or_else(patient);
    moves.map_or_else(|| chore(turn, eye), Goal::Plot)
}

/// What it does with nothing better left, while there is time for it and for
/// the way back to the Milk Bar: the beacon first, if there is one.
fn chore(turn: &Turn, eye: &Eye) -> Goal {
    if turn.left() < eye.rules.bots.trip_ticks {
        return BAR;
    }
    if let Some(beacon) = eye.colony.beacon {
        return Goal::Plot(beacon);
    }
    let from = turn.plot().unwrap_or(eye.colony.port);
    let chore = eye.chore(from, turn.has_incited);
    chore.map_or(BAR, |(plot, input)| Goal::Chore(plot, input))
}

const fn alloy(eye: &Eye) -> i32 {
    eye.colony.holding(eye.seat).stock[Good::Alloy as usize]
}

/// Whether it can pay for another outfit for a human who has one.
fn can_outfit(eye: &Eye) -> bool {
    eye.colony.holding(eye.seat).credits >= eye.next_outfit()
}

/// The outfitter for the best job on its empty plots.
fn outfitter(eye: &Eye) -> Goal {
    Goal::Room(Room::Outfitter(eye.best_waiting(&eye.values()).0))
}

/// Where a human with a job goes: to the plot that job is worth most on, or
/// back to the outfitters when another is worth that much more.
fn placing(job: Good, turn: &Turn, eye: &Eye) -> Goal {
    let values = eye.values();
    let worth = |plot: &PlotId| eye.worth(*plot, job, &values);
    let Some(plot) = eye.waiting().max_by_key(worth) else {
        return BAR;
    };
    let (best, most) = eye.best_waiting(&values);
    let has_time = turn.left() >= eye.rules.bots.trip_ticks;
    if eye.is_worth_moving(most - worth(&plot)) && can_outfit(eye) && has_time {
        Goal::Room(Room::Outfitter(best))
    } else {
        Goal::Plot(plot)
    }
}

/// The way to the middle of a room: out of the one it is in, along the corridor
/// and through the opening. `None` once it is there.
fn way_into(room: Room, at: Position, speed: u16) -> Option<Direction> {
    let is_elsewhere = Room::at(at).is_some_and(|here| here != room);
    if is_elsewhere {
        return Some(into_corridor(at));
    }
    let mut to = room.floor().middle();
    if !room.floor().spans(at.x) {
        to.y = CORRIDOR_WAY;
    }
    towards(at, to, speed)
}

/// The way from a room to the corridor.
const fn into_corridor(at: Position) -> Direction {
    if at.y < CORRIDOR_WAY {
        Direction::South
    } else {
        Direction::North
    }
}

/// Out of the room it is in, and then to the end of the corridor on the plot's
/// side of the base, or the nearer one for a plot straight up or down from it. By
/// the edge of the map there is only one.
fn way_out(at: Position, plot: PlotId, port: PlotId) -> Direction {
    if Room::at(at).is_some() {
        return into_corridor(at);
    }
    let is_west = (plot.column(), at.x) < (port.column(), CORRIDOR.middle().x);
    if Doors::of(port).leads_west(is_west) {
        Direction::West
    } else {
        Direction::East
    }
}

/// The way to a plot. Beside the port it first leaves the port's row, so it
/// doesn't walk back in.
fn way_to(plot: PlotId, at: Position, eye: &Eye) -> Option<Direction> {
    let mut to = plot.middle();
    let port = eye.colony.port.row();
    if PlotId::under(at).row() == port && plot.row() != port {
        to.x = at.x;
    }
    towards(at, to, eye.rules.walk_speed)
}
