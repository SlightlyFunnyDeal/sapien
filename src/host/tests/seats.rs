//! Seats that change hands while a game goes on.

use super::*;
use crate::sim::{Input, UprisingStage};

const TWO: [Player; SEATS] = [PERSON, PERSON, STEWARD, STEWARD];

/// Plays on, going on from everything there is to read, until `look` finds something in
/// what the first seat sees.
fn until<T>(host: &mut Host, look: impl Fn(&Phase) -> Option<T>) -> T {
    for _ in 0..40_000 {
        let phase = host.view(SeatId::FIRST).phase;
        if let Some(found) = look(&phase) {
            return found;
        }
        if phase.left_to_read().is_some() {
            for seat in SeatId::ALL {
                host.handle(seat, Input::Act);
            }
        }
        host.step();
    }
    panic!("it never came")
}

const fn standings(phase: &Phase) -> Option<u16> {
    match phase {
        Phase::Standings { left } => Some(*left),
        _ => None,
    }
}

const fn report(phase: &Phase) -> Option<u16> {
    match phase {
        Phase::Uprising(uprising) => match uprising.stage {
            UprisingStage::Report { left } => Some(left),
            _ => None,
        },
        _ => None,
    }
}

#[test]
fn a_game_whose_seats_changed_hands_is_the_same_when_played_again() {
    let mut first = host(TWO);
    let mut keys = 7;
    let (you, other) = (SeatId(0), SeatId(1));
    fidget(&mut first, &mut keys, 900);
    first.hand_over(other, Player::Bot(Temper::Agitator));
    fidget(&mut first, &mut keys, 2000);
    first.hand_over(you, STEWARD);
    first.hand_over(SeatId(2), PERSON);
    fidget(&mut first, &mut keys, 1500);
    first.hand_over(you, PERSON);
    fidget(&mut first, &mut keys, 1600);
    // After the last tick.
    first.hand_over(other, PERSON);
    assert_eq!(first.log().ticks(), 6000);
    assert_plays_again(first, host(TWO), keys);
}

#[test]
fn whoever_gets_a_seat_finds_the_cat_standing_and_nothing_left_to_play() {
    let mut host = host(TWO);
    let you = SeatId::FIRST;
    host.handle(you, EAST);
    host.tick();
    assert_eq!(host.view(you).walking, Some(Direction::East));
    let cats = host.view(you).colony.cats;
    host.handle(you, Input::Walk(Some(Direction::West)));
    host.hand_over(you, STEWARD);
    host.handle(you, EAST);
    let told: Vec<_> = host.tick().iter().map(|(seat, _)| seat.0).collect();
    assert_eq!(told, [1], "a bot is told nothing");
    let view = host.view(you);
    assert_eq!((view.walking, view.colony.cats), (None, cats));
    assert_eq!(view.people, [false, true, false, false]);

    host.hand_over(you, PERSON);
    host.handle(you, EAST);
    let told: Vec<_> = host.tick().iter().map(|(seat, _)| seat.0).collect();
    assert_eq!(told, [0, 1]);
    assert_eq!(host.view(you).walking, Some(Direction::East));
    host.hand_over(you, PERSON);
    host.tick();
    assert_eq!(host.view(you).walking, None, "it was the other who walked");

    let log = host.log().clone();
    host.hand_over(SeatId(9), PERSON);
    assert_eq!(host.log(), &log, "there is no such seat");
}

#[test]
fn a_bot_that_took_a_seat_plays_it_until_it_is_taken_back() {
    let mut host = host([PERSON; SEATS]);
    for seat in SeatId::ALL {
        host.hand_over(seat, STEWARD);
    }
    until(&mut host, |phase| {
        matches!(phase, Phase::LandRush(_)).then_some(())
    });
    host.hand_over(SeatId(0), PERSON);
    until(&mut host, |phase| {
        matches!(phase, Phase::Auction(_)).then_some(())
    });
    let colony = host.view(SeatId::FIRST).colony;
    let at_work = SeatId::ALL.map(|seat| colony.jobs(seat).count());
    assert_eq!(at_work, [0, 1, 1, 1]);
}

#[test]
fn a_table_waits_for_who_sits_there_now() {
    let mut rules = Rules::standard();
    rules.unrest.start = 10_000;
    let world = World::of(WorldId::Temperate);
    let mut host = Host::new(rules.clone(), &world, TWO, 7);
    for table in [standings, report] {
        let whole = until(&mut host, table);
        assert_eq!(whole, rules.standings.read_ticks);
        host.handle(SeatId(1), Input::Act);
        host.step();
        assert_eq!(table(&host.view(SeatId::FIRST).phase), Some(whole - 1));
        assert_eq!(host.view(SeatId::FIRST).ready, [false, true, false, false]);

        // One person has all the time there is.
        host.hand_over(SeatId(1), STEWARD);
        host.step();
        host.step();
        assert_eq!(table(&host.view(SeatId::FIRST).phase), Some(whole - 1));

        // Whoever comes has read nothing, whatever the one before them did.
        host.hand_over(SeatId(1), PERSON);
        host.step();
        assert_eq!(host.view(SeatId::FIRST).ready, [false; SEATS]);
        assert_eq!(table(&host.view(SeatId::FIRST).phase), Some(whole - 2));

        for seat in [0, 1] {
            host.hand_over(SeatId(seat), STEWARD);
        }
        host.step();
        assert_eq!(table(&host.view(SeatId::FIRST).phase), None);
        host.hand_over(SeatId(0), PERSON);
        host.hand_over(SeatId(1), PERSON);
    }
}
