//! The host's tests: who it listens to, and who it tells.

mod contact;
mod golden;
mod limits;
mod line;
mod mode;
mod room;
mod seats;

use super::*;
use crate::sim::{Direction, Phase, PlotId, Race, Suit, Turn, WorldId};

const EAST: Input = Input::Walk(Some(Direction::East));
/// Nobody has a name.
const NAMES: [Name; SEATS] = [Name::NONE; SEATS];
const STEWARD: Player = Player::Bot(Temper::Steward);
const PERSON: Player = Player::Person(Cat {
    race: Race::Orange,
    suit: Suit::Red,
});

/// Somebody against one bot of each temper.
fn against_each() -> [Player; SEATS] {
    let bots = Temper::ALL.map(Player::Bot);
    [PERSON, bots[0], bots[1], bots[2]]
}

fn host(players: [Player; SEATS]) -> Host {
    Host::new(
        Rules::standard(),
        &World::of(WorldId::Temperate),
        players,
        7,
    )
}

/// What a tick brought while nobody said a word.
const fn quiet(view: View, events: Vec<Event>) -> Update {
    let said = Vec::new();
    Update { view, events, said }
}

#[test]
fn only_people_are_told_and_only_they_are_heard() {
    let mut host = host([PERSON, STEWARD, PERSON, STEWARD]);
    for seat in [0, 1, 2, 9] {
        host.handle(SeatId(seat), EAST);
    }
    let updates = host.tick();
    let told: Vec<_> = updates.iter().map(|(seat, _)| seat.0).collect();
    assert_eq!(told, [0, 2]);
    let walking = SeatId::ALL.map(|seat| host.view(seat).walking.is_some());
    assert_eq!(walking, [true, false, true, false]);
    assert_eq!(updates[0].1.view, host.view(SeatId(0)));
}

#[test]
fn in_the_jungle_a_seat_hears_a_plotter_only_next_to_its_own_cat() {
    let world = World::of(WorldId::Jungle);
    let mut rules = Rules::standard();
    rules.unrest.moods = [0, i32::MAX, i32::MAX];
    rules.unrest.plotting = 1000;
    let bots = [Temper::Steward, Temper::Agitator].map(Player::Bot);
    let mut host = Host::new(rules, &world, [bots[0], bots[1], bots[0], bots[1]], 7);
    let mut heard = 0;
    for _ in 0..12_000 {
        host.step();
        for seat in SeatId::ALL {
            // What a bot goes by, as a person does.
            let view = host.view(seat);
            let turn = view.phase.turn().filter(|turn| turn.seat == seat);
            let cat = turn.and_then(Turn::plot);
            for plot in PlotId::all() {
                let is_near = cat.is_some_and(|cat| cat.steps_to(plot) <= 1);
                let is_plotting = view.colony.plot(plot).is_plotting();
                assert!(is_near || !is_plotting, "{plot:?} by {seat:?}");
                heard += u32::from(is_plotting);
            }
        }
    }
    assert!(heard > 0, "somebody walks past one");
}

#[test]
fn an_input_is_played_once() {
    let mut host = host([PERSON, STEWARD, STEWARD, STEWARD]);
    // Past the landing, the table and the lift-off.
    for _ in 0..3 {
        host.handle(SeatId(0), Input::Act);
        host.tick();
    }
    let cursor = |host: &Host| match host.view(SeatId(0)).phase {
        Phase::LandRush(rush) => rush.cursors[0],
        other => panic!("{other:?}"),
    };
    let start = cursor(&host);
    host.handle(SeatId(0), EAST);
    host.handle(SeatId(0), Input::Walk(None));
    host.tick();
    let next = PlotId(start.0 + 1);
    assert_eq!(cursor(&host), next, "a tap shorter than a tick");
    host.tick();
    assert_eq!(cursor(&host), next);
}

#[test]
fn the_bots_reckon_with_the_world_they_are_on() {
    let desert = World::of(WorldId::Desert);
    let (rules, players) = (Rules::standard(), [STEWARD; SEATS]);
    let mut told = Host::new(rules.clone(), &desert, players, 7);
    for seat in SeatId::ALL {
        // What Desert changes is the same when it is changed twice.
        told.train(seat, &rules.on(&desert));
    }
    let mut host = Host::new(rules, &desert, players, 7);
    for _ in 0..3000 {
        assert_eq!(host.step(), told.step());
    }
}

/// What somebody who presses keys at random does next.
fn random_input(keys: &mut u32) -> Input {
    *keys ^= *keys << 13;
    *keys ^= *keys >> 17;
    *keys ^= *keys << 5;
    let axis = |bits: u32| (bits % 3) as i32 - 1;
    match *keys % 9 {
        0 | 3 => Input::Act,
        6 if keys.is_multiple_of(2) => Input::Overwork,
        6 if keys.is_multiple_of(5) => Input::Incite,
        6 => Input::Inspect,
        _ => Input::Walk(Direction::from_axes(axis(*keys >> 8), axis(*keys >> 16))),
    }
}

/// Plays `ticks` with somebody at the keys, from where `keys` got to.
fn fidget(host: &mut Host, keys: &mut u32, ticks: u64) {
    for tick in 0..ticks {
        if tick.is_multiple_of(7) {
            host.handle(SeatId(0), random_input(keys));
        }
        host.step();
    }
}

/// Checks that a game is the same when it is played again from its log by a host that is
/// opened as it was, and goes on the same with the keys from where they got to.
fn assert_plays_again(mut first: Host, mut again: Host, mut keys: u32) {
    let mut ticks = 0;
    again.replay(first.log(), |host, _| {
        ticks += 1;
        assert_eq!(host.view(SeatId(0)).tick, ticks);
    });
    assert_eq!(ticks, first.log().ticks());
    assert_eq!(again.mark(), first.mark());
    assert_eq!(again.view(SeatId(0)), first.view(SeatId(0)));
    assert_eq!(again.log(), first.log(), "it can be kept again");

    let mut other_keys = keys;
    fidget(&mut first, &mut keys, 3000);
    fidget(&mut again, &mut other_keys, 3000);
    assert_eq!(again.mark(), first.mark(), "the bots are where they were");
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen_test::wasm_bindgen_test)]
#[cfg_attr(not(target_arch = "wasm32"), test)]
fn a_game_played_again_from_its_log_is_the_same_and_goes_on_the_same() {
    let players = [PERSON, STEWARD, STEWARD, STEWARD];
    let mut first = host(players);
    let mut keys = 7;
    fidget(&mut first, &mut keys, 6000);
    let round = first.view(SeatId(0)).colony.round;
    assert!(round >= 2, "it got somewhere: {round}");
    assert_eq!(first.log().ticks(), 6000);
    assert_plays_again(first, host(players), keys);
}

#[test]
fn a_game_that_went_otherwise_has_another_mark() {
    let players = [PERSON, STEWARD, STEWARD, STEWARD];
    let mut first = host(players);
    fidget(&mut first, &mut 7, 3000);
    let marked = |log: &Log| {
        let mut again = host(players);
        again.replay(log, |_, _| {});
        again.mark()
    };
    let mut log = first.log().clone();
    assert_eq!(marked(&log), first.mark());
    log.ticks += 1;
    assert_ne!(marked(&log), first.mark());
    log.ticks -= 1;
    log.inputs.clear();
    assert_ne!(marked(&log), first.mark());

    // One key more: it cuts the landing short.
    log.ticks = 9;
    let idle = marked(&log);
    log.inputs.push((0, SeatId(0), Input::Act));
    assert_ne!(marked(&log), idle);

    // What nobody can see counts too.
    let mut rules = Rules::standard();
    rules.unrest.start += 1;
    let temperate = World::of(WorldId::Temperate);
    let (one, other) = (host(players), Host::new(rules, &temperate, players, 7));
    assert_eq!(one.view(SeatId(0)), other.view(SeatId(0)));
    assert_ne!(one.mark(), other.mark());
}
