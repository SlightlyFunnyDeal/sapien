//! What happens to one trader: who gets which, how often, and who hears of it.

use super::*;

const CLAIM: Incident = Incident {
    cause: Cause::Claim,
    gain: Gain::Credits(75),
};
const VASE: Incident = Incident {
    cause: Cause::Vase,
    gain: Gain::Credits(-40),
};

/// A game in its first land rush, whose turns all start with something of these
/// kinds, with you `place` in the order.
fn certain(good: &[Incident], bad: &[Incident], place: usize) -> Game {
    let mut game = rushing(0);
    game.rules.incidents.chance = 1000;
    (game.secrets.incidents.good, game.secrets.incidents.bad) = (good.to_vec(), bad.to_vec());
    let mut order = vec![RIVAL, SeatId(2), SeatId(3)];
    order.insert(place, YOU);
    game.colony.order = order.try_into().unwrap();
    game
}

/// Runs until it is your turn.
fn to_your_turn(game: &mut Game) {
    until(
        game,
        |phase| matches!(phase, Phase::Turn(turn) if turn.seat == YOU),
    );
}

/// What your turn starts with, `place` in the order, by twenty rolls of the dice.
fn dealt(place: usize) -> Vec<(Option<Incident>, i32)> {
    let deal = |seed| {
        let mut game = certain(&[CLAIM; 4], &[VASE; 4], place);
        game.chance.incidents = Dice::new(seed, 12);
        to_your_turn(&mut game);
        let credits = game.colony.holding(YOU).credits;
        (the_turn(&mut game).incident, credits)
    };
    (0..20).map(deal).collect()
}

#[test]
fn the_leader_only_has_bad_ones_and_last_place_only_good_ones() {
    let (claim, vase) = ((Some(CLAIM), 775), (Some(VASE), 660));
    assert!(dealt(0).iter().all(|it| *it == claim));
    assert!(dealt(3).iter().all(|it| *it == vase));
    let between = dealt(1);
    assert!(between.contains(&claim) && between.contains(&vase));
}

#[test]
fn about_one_turn_in_four_starts_with_one_and_none_comes_twice() {
    let (mut turns, mut all) = (0, 0);
    for seed in 0..30 {
        let seats = [Seat::Bot; SEATS];
        let mut rules = Rules::standard();
        rules.uprising.from = 1_000_000;
        let mut game = Game::new(rules, &World::of(WorldId::Temperate), seats, seed);
        let mut seen: Vec<Cause> = Vec::new();
        let mut before = None;
        while game.phase != Phase::Over {
            game.step(&[]);
            let now = match &game.phase {
                Phase::Turn(turn) => Some((game.colony.round, turn.seat, turn.incident)),
                _ => None,
            };
            if now != before {
                turns += usize::from(now.is_some());
                seen.extend(now.and_then(|(_, _, incident)| Some(incident?.cause)));
            }
            before = now;
        }
        let count = seen.len();
        seen.sort_by_key(|cause| *cause as u8);
        seen.dedup();
        assert_eq!(seen.len(), count, "seed {seed}");
        all += count;
    }
    assert_eq!(turns, 30 * 36);
    assert!((200..310).contains(&all), "{all} in {turns} turns");
}

#[test]
fn nobody_is_asked_for_more_than_they_have() {
    let tasting = Incident {
        cause: Cause::Tasting,
        gain: Gain::Goods(Good::Rations, -2),
    };
    for (credits, rations, expected) in [(40, 9, Some(VASE)), (39, 2, Some(tasting)), (39, 1, None)]
    {
        let mut game = certain(&[], &[tasting, VASE], 3);
        for holding in &mut game.colony.holdings {
            (holding.credits, holding.stock[0]) = (0, 0);
        }
        let holding = game.colony.holding_mut(YOU);
        (holding.credits, holding.stock[0]) = (credits, rations);
        to_your_turn(&mut game);
        assert_eq!(the_turn(&mut game).incident, expected);
        let holding = game.colony.holding(YOU);
        let left = match expected {
            Some(VASE) => (0, 9),
            Some(_) => (39, 0),
            None => (39, 1),
        };
        assert_eq!((holding.credits, holding.stock[0]), left);
    }
}

#[test]
fn a_human_follows_only_a_trader_with_a_plot_for_them() {
    let follower = Incident {
        cause: Cause::Follower,
        gain: Gain::Human(Good::Rations),
    };
    for has_plot in [false, true] {
        let mut game = certain(&[follower], &[], 0);
        own(&mut game, YOU, Terrain::Flat, Some(Good::Power));
        if has_plot {
            own(&mut game, YOU, Terrain::Flat, None);
        }
        let depot = game.colony.depot;
        to_your_turn(&mut game);
        let hands = the_turn(&mut game).hands;
        let led = Hands::human(Some(Good::Rations), 0);
        assert_eq!(hands, if has_plot { led } else { Hands::Empty });
        assert_eq!(game.colony.depot, depot, "they are not the Depot's");
    }
}

#[test]
fn only_the_trader_it_happens_to_is_told() {
    let mut game = certain(&[CLAIM], &[], 0);
    let events = until(&mut game, |phase| matches!(phase, Phase::Turn(_)));
    let told = |seat| match game.view(seat).phase {
        Phase::Turn(turn) => turn.incident,
        other => panic!("{other:?}"),
    };
    let expected = [Some(CLAIM), None, None, None];
    assert_eq!(SeatId::ALL.map(told), expected);
    assert_eq!(told(SeatId(9)), None);
    let text = format!("{events:?}");
    assert!(
        !text.contains("Claim,") && !text.contains("Credits"),
        "{text}"
    );
}

/// A game like [`certain`], where the rules spare your race anything bad.
fn spared(good: &[Incident], bad: &[Incident], place: usize) -> Game {
    let mut game = certain(good, bad, place);
    let race = game.colony.cats[0].race;
    game.rules.races[race as usize].is_spared = true;
    for cat in &mut game.colony.cats[1..] {
        cat.race = Race::ALL[(race as usize + 1) % 9];
    }
    game
}

#[test]
fn nothing_bad_happens_to_a_void_who_alone_is_told_what_missed_them() {
    let mut game = spared(&[], &[], 3);
    until(
        &mut game,
        |phase| matches!(phase, Phase::Turn(turn) if turn.seat == SeatId(3)),
    );
    game.secrets.incidents.bad = vec![VASE];
    let before = game.colony.holding(YOU).credits;
    to_your_turn(&mut game);
    assert_eq!(game.colony.holding(YOU).credits, before);
    assert_eq!(game.secrets.incidents.bad, [VASE], "it stays for another");
    let turn = the_turn(&mut game);
    assert_eq!((turn.incident, turn.was_spared), (None, true));
    assert!(turn.reading > 0, "there is a box to read");
    let told = SeatId::ALL.map(|seat| game.view(seat).phase.turn().unwrap().was_spared);
    assert_eq!(told, [true, false, false, false]);

    let mut game = spared(&[CLAIM], &[], 0);
    to_your_turn(&mut game);
    let turn = the_turn(&mut game);
    assert_eq!((turn.incident, turn.was_spared), (Some(CLAIM), false));

    let mut game = spared(&[], &[], 3);
    to_your_turn(&mut game);
    assert!(!the_turn(&mut game).was_spared, "nothing was due");
}

#[test]
fn no_key_counts_while_a_person_reads_and_a_bot_sets_off_at_once() {
    let mut game = certain(&[CLAIM], &[], 0);
    to_your_turn(&mut game);
    let (read, wait) = (
        u32::from(game.rules.incidents.read_ticks),
        game.rules.turn.wait_ticks,
    );
    for _ in 0..read {
        game.step(&[(YOU, Input::Act), (YOU, Input::Walk(Some(Direction::East)))]);
    }
    assert_eq!(the_turn(&mut game).clock, Clock::Waiting(wait));
    game.step(&[]);
    let ticks = game.rules.turn.ticks;
    assert_eq!(the_turn(&mut game).clock, Clock::Running(ticks - 1));

    let mut game = certain(&[CLAIM], &[], 1);
    game.colony.order = [RIVAL, YOU, SeatId(2), SeatId(3)];
    until(&mut game, |phase| matches!(phase, Phase::Turn(_)));
    let turn = the_turn(&mut game);
    assert_eq!((turn.seat, turn.incident), (RIVAL, Some(CLAIM)));
    assert_eq!((turn.reading, &turn.clock), (0, &Clock::Waiting(wait)));
}

#[test]
fn the_shipped_ones_are_what_their_lists_say() {
    let rules = Rules::standard().incidents;
    assert!(rules.good.iter().all(|it| it.gain.is_good()));
    assert!(rules.bad.iter().all(|it| !it.gain.is_good()));
    assert_eq!((rules.good.len(), rules.bad.len()), (7, 7));
}
