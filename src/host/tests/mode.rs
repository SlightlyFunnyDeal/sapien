//! Whole games of the other modes.

use super::*;
use crate::sim::{Difficulty, Good, Hands, Mode};

/// The bots of a whole game.
const BOTS: [Player; SEATS] = [
    Player::Bot(Temper::Steward),
    Player::Bot(Temper::Monopolist),
    Player::Bot(Temper::Agitator),
    STEWARD,
];

/// A game of `mode` that starts on Temperate.
fn played(mode: Mode, players: [Player; SEATS], seed: u64) -> Host {
    let rules = Rules::standard().played(Difficulty::Standard, mode);
    Host::new(rules, &World::of(WorldId::Temperate), players, seed)
}

#[test]
fn nobody_has_anything_to_do_with_nepeta_in_a_quick_game() {
    let mut host = played(Mode::Quick, BOTS, 7);
    let mut most = 0;
    while !matches!(host.phase(), Phase::Over) {
        host.step();
        let view = host.view(SeatId(0));
        let nepeta = Good::Nepeta as usize;
        let at_work = view.colony.plots.iter().filter(|it| it.human.is_some());
        most = most.max(at_work.count());
        assert!(view.colony.holdings.iter().all(|it| it.stock[nepeta] == 0));
        assert!(view.colony.plots.iter().all(|plot| plot.richness.is_none()));
        if let Phase::Turn(turn) = &view.phase {
            let is_nepeta = |job| job == Some(Good::Nepeta);
            assert!(!matches!(turn.hands, Hands::Human { job, .. } if is_nepeta(job)));
            assert_ne!(turn.hands, Hands::Survey);
        }
    }
    assert_eq!(host.view(SeatId(0)).colony.round, 5);
    assert!(most > 10, "and yet they are busy: {most}");
}

#[test]
fn nobody_hears_of_the_next_world_before_the_one_they_are_on_is_done() {
    let mut host = played(Mode::Campaign, BOTS, 7);
    let mut worlds = Vec::new();
    let mut at_work = Vec::new();
    while !matches!(host.phase(), Phase::Over) {
        host.step();
        for seat in SeatId::ALL {
            let view = host.view(seat);
            let (journey, colony) = (&view.journey, &view.colony);
            assert!(view.humans.is_none() || view.phase == Phase::Over);
            let is_over = matches!(view.phase, Phase::Standings { .. } | Phase::Departure(_))
                && colony.round == 9;
            assert_eq!(journey.next.is_some(), is_over, "{:?}", view.phase);
            assert!(journey.done.len() <= worlds.len().max(1));
            if worlds.last() != Some(&colony.world) {
                worlds.push(colony.world);
                at_work.push(0);
            }
            let working = colony.plots.iter().filter(|it| it.human.is_some()).count();
            let most = at_work.last_mut().unwrap();
            *most = working.max(*most);
        }
    }
    assert_eq!(worlds.len(), 3);
    assert!(at_work.iter().all(|most| *most > 15), "{at_work:?}");
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen_test::wasm_bindgen_test)]
#[cfg_attr(not(target_arch = "wasm32"), test)]
fn a_campaign_played_again_from_its_log_is_the_same_on_its_second_world() {
    let players = [PERSON, BOTS[1], BOTS[2], STEWARD];
    let open = || played(Mode::Campaign, players, 7);
    let (mut first, mut keys) = (open(), 7);
    while first.view(SeatId(0)).colony.world == WorldId::Temperate {
        fidget(&mut first, &mut keys, 1000);
    }
    assert_plays_again(first, open(), keys);
}
