//! The Uprising: when it comes, who leaves, the hunts, and what they leave
//! behind.

use super::*;
use crate::bots::{Bot, Temper};

/// A game in its first round's land rush, with this much Unrest and these
/// plots: whose, and whether their human works late.
fn rushing(unrest: i32, plots: &[(SeatId, bool)]) -> Game {
    let mut game = super::rushing(unrest);
    for (seat, is_overworked) in plots {
        let plot = own(&mut game, *seat, Terrain::Flat, Some(Good::Power));
        worker(&mut game, plot).is_overworked = *is_overworked;
    }
    game
}

/// Plays on until the land rush and any sale are over.
fn begin(game: &mut Game) -> Vec<Event> {
    until(game, |phase| {
        matches!(phase, Phase::Turn(_) | Phase::Uprising(_))
    })
}

/// A game in which this many humans of `owner` have just risen.
fn risen(loose: usize, owner: SeatId) -> Game {
    let mut game = rushing(20_000, &vec![(owner, false); 2 * loose]);
    begin(&mut game);
    assert_eq!(uprising(&mut game).loose.len(), loose);
    game
}

fn uprising(game: &mut Game) -> &mut Uprising {
    match &mut game.phase {
        Phase::Uprising(uprising) => uprising,
        other => panic!("{other:?}"),
    }
}

fn hunt(game: &mut Game) -> &mut Hunt {
    match &mut uprising(game).stage {
        UprisingStage::Hunt(hunt) => hunt,
        other => panic!("{other:?}"),
    }
}

const fn at(x: i32, y: i32) -> Position {
    Position {
        x: x * SUBPIXELS,
        y: y * SUBPIXELS,
    }
}

/// Your hunt, with humans of `RIVAL` who stay where they are put.
fn hunting(places: &[Position]) -> Game {
    let mut game = risen(places.len(), RIVAL);
    game.rules.uprising.run_speed = 0;
    let wait = game.rules.turn.wait_ticks;
    let uprising = uprising(&mut game);
    for (human, place) in uprising.loose.iter_mut().zip(places) {
        (human.hunter, human.at) = (YOU, *place);
    }
    uprising.stage = UprisingStage::Hunt(Hunt {
        seat: YOU,
        at: at(72, 40),
        clock: Clock::Waiting(wait),
        rest: 0,
    });
    game
}

fn stock(game: &Game, seat: SeatId) -> [i32; 4] {
    game.colony.holding(seat).stock
}

pub(super) fn is_report(phase: &Phase) -> bool {
    matches!(phase, Phase::Uprising(it) if matches!(it.stage, UprisingStage::Report { .. }))
}

#[test]
fn the_chance_starts_once_it_is_not_calm_and_is_12_per_mille_a_point() {
    let rules = Rules::standard().uprising;
    let unrest = [0, 2500, 2600, 5000, 7500, 10_800, 30_000];
    let expected = [0, 0, 12, 300, 600, 996, 1000];
    assert_eq!(unrest.map(|it| rules.chance(it)), expected);
}

#[test]
fn it_comes_as_often_as_the_chance_says_and_never_with_nobody_to_rise() {
    let risings = |unrest, humans| {
        let come = (0..200).filter(|seed| {
            let mut game = rushing(unrest, &vec![(YOU, false); humans]);
            game.chance.uprising = Dice::new(*seed, 10);
            matches!(game.begin_turns(&mut Vec::new()), Phase::Uprising(_))
        });
        come.count()
    };
    assert_eq!(risings(2500, 4), 0);
    assert!((90..150).contains(&risings(7500, 4)), "120 on average");
    assert_eq!(risings(11_000, 4), 200);
    assert_eq!(risings(11_000, 1), 0, "half of one is nobody");
}

#[test]
fn half_leave_and_those_who_work_late_go_first() {
    let mut plots = vec![(YOU, false); 5];
    plots.extend([(RIVAL, true); 2]);
    let mut game = rushing(20_000, &plots);
    game.colony
        .plots
        .iter_mut()
        .for_each(|plot| plot.produced = 4);
    let events = begin(&mut game);
    assert!(events.contains(&Event::Rose(3)), "7 at work: {events:?}");
    let loose = uprising(&mut game).loose.clone();
    let of_rival = loose.iter().filter(|human| human.owner == RIVAL);
    assert_eq!(of_rival.count(), 2);
    for human in &loose {
        let left = game.colony.plot(human.from);
        assert_eq!((left.human, left.produced), (None, 0));
        assert_eq!(PlotId::under(human.at), human.from);
    }
    let mut left = game.colony.plots.iter().filter_map(|plot| plot.human);
    assert_eq!(left.clone().count(), 4);
    assert!(left.all(|human| !human.is_overworked));
}

#[test]
fn the_incited_go_before_those_who_work_late() {
    let plots = [(YOU, true), (YOU, true), (RIVAL, false), (RIVAL, false)];
    let mut game = rushing(20_000, &plots);
    for human in game.colony.humans_mut() {
        if !human.is_overworked {
            human.plotting = Plotting::Incited;
        }
    }
    begin(&mut game);
    let owners: Vec<_> = uprising(&mut game)
        .loose
        .iter()
        .map(|it| it.owner)
        .collect();
    assert_eq!(owners, [RIVAL, RIVAL]);
}

#[test]
fn working_late_is_remembered_until_the_turns_begin() {
    let mut game = before(0);
    let plot = own(&mut game, YOU, Terrain::Flat, Some(Good::Power));
    worker(&mut game, plot).is_overworked = true;
    until(&mut game, |phase| matches!(phase, Phase::Standings { .. }));
    assert!(game.colony.plot(plot).is_overworked());
    game.step(&[(YOU, Input::Act)]);
    begin(&mut game);
    assert!(!game.colony.plot(plot).is_overworked());
}

#[test]
fn everyone_gets_a_share_and_the_first_in_order_the_odd_one() {
    let mut game = risen(6, YOU);
    let order = game.colony.order;
    let uprising = uprising(&mut game);
    let shares = order.map(|seat| uprising.quarry(seat).count());
    assert_eq!(shares, [2, 2, 1, 1]);
}

#[test]
fn hunts_follow_the_order_and_one_with_nobody_in_it_is_skipped() {
    let mut game = risen(3, YOU);
    let order = game.colony.order;
    let mut hunters = Vec::new();
    while !is_report(&game.phase) {
        hunters.extend(uprising(&mut game).hunter());
        game.step(&[]);
    }
    hunters.dedup();
    assert_eq!(hunters, order[..3]);
}

#[test]
fn a_hunt_starts_in_the_middle_of_the_map_wherever_the_base_is() {
    for port in [PlotId::at(4, 2), PlotId::at(8, 2), PlotId::at(0, 4)] {
        let mut game = risen(2, RIVAL);
        game.colony.port = port;
        until(
            &mut game,
            |phase| matches!(phase, Phase::Uprising(it) if matches!(it.stage, UprisingStage::Hunt(_))),
        );
        assert_eq!(hunt(&mut game).at, at(72, 53));
    }
}

#[test]
fn those_who_leave_first_are_in_anyone_s_hunt() {
    let hunters = (0..8).map(|seed| {
        let mut plots = vec![(RIVAL, false); 7];
        plots.push((YOU, true));
        let mut game = rushing(20_000, &plots);
        game.chance.uprising = Dice::new(seed, 10);
        begin(&mut game);
        let loose = &uprising(&mut game).loose;
        let first = loose.iter().find(|human| human.owner == YOU);
        first.expect("whoever works late leaves").hunter
    });
    let mut hunters: Vec<_> = hunters.collect();
    hunters.sort_unstable_by_key(|seat| seat.0);
    hunters.dedup();
    assert!(hunters.len() > 1, "{hunters:?}");
}

#[test]
fn time_up_in_one_hunt_leaves_the_others_quarry_loose() {
    let mut game = hunting(&[at(20, 20), at(30, 30)]);
    game.colony.order = SeatId::ALL;
    uprising(&mut game).loose[1].hunter = RIVAL;
    hunt(&mut game).clock = Clock::Running(1);
    game.step(&[]);
    assert_eq!(uprising(&mut game).loose.len(), 1);
    assert_eq!(hunt(&mut game).seat, RIVAL);
}

#[test]
fn a_hunt_waits_for_a_key_and_then_lasts_20_seconds() {
    let mut game = hunting(&[at(20, 20)]);
    game.rules.uprising.dawdle = u16::MAX;
    idle(&mut game, 10);
    assert!(matches!(hunt(&mut game).clock, Clock::Waiting(90)));
    let mut events = game.step(&[(YOU, Input::Walk(None))]);
    assert_eq!(hunt(&mut game).clock, Clock::Running(399));
    events.extend(idle(&mut game, 398));
    assert_eq!(hunt(&mut game).clock, Clock::Running(1));
    assert!(events.contains(&Event::Countdown(5)));
    events = idle(&mut game, 1);
    let escaped = |event: &Event| matches!(event, Event::Escaped { owner: RIVAL, .. });
    assert!(events.iter().any(escaped), "whoever is left: {events:?}");
    assert!(uprising(&mut game).hunter().is_none());
}

#[test]
fn a_pounce_takes_the_nearest_in_reach_and_makes_two_rations() {
    let (near, far) = (at(77, 40), at(66, 40));
    let mut game = hunting(&[far, near]);
    let before = [YOU, RIVAL].map(|seat| stock(&game, seat));
    let events = game.step(&[(YOU, Input::Act)]);
    let caught = Event::Caught {
        seat: YOU,
        at: near,
    };
    assert_eq!(events, [caught]);
    assert_eq!(hunt(&mut game).at, near, "the cat lands on them");
    let rest = game.rules.uprising.catch_ticks;
    assert_eq!(hunt(&mut game).rest, rest);
    assert_eq!(stock(&game, YOU)[0], before[0][0] + 2);
    assert_eq!(stock(&game, RIVAL), before[1]);
    let uprising = uprising(&mut game);
    assert_eq!(uprising.loose.len(), 1);
    let haul = uprising.hauls[0];
    assert_eq!((haul.caught, haul.rations), (1, 2));
}

#[test]
fn the_last_catch_ends_the_hunt_at_once() {
    let mut game = hunting(&[at(72, 40)]);
    game.step(&[(YOU, Input::Act)]);
    assert!(matches!(uprising(&mut game).stage, UprisingStage::Dust(_)));
}

#[test]
fn a_miss_keeps_the_cat_down_for_a_while() {
    let is_near = |x| at(x, 40).is_within(at(72, 40), 8);
    assert_eq!((is_near(80), is_near(81)), (true, false));
    // Just out of reach, and another trader's.
    let mut game = hunting(&[at(81, 40), at(72, 40)]);
    uprising(&mut game).loose[1].hunter = RIVAL;
    let events = game.step(&[(YOU, Input::Act)]);
    assert_eq!(
        events,
        [Event::Missed {
            seat: YOU,
            at: at(72, 40)
        }]
    );
    let east = [(YOU, Input::Walk(Some(Direction::East)))];
    game.step(&east);
    game.step(&[(YOU, Input::Act)]);
    idle(&mut game, 10);
    assert_eq!(hunt(&mut game).at, at(72, 40), "12 ticks in all");
    idle(&mut game, 1);
    assert_eq!(hunt(&mut game).at.x, 72 * SUBPIXELS + 614);
}

#[test]
fn a_loose_human_makes_for_one_side_and_is_gone_with_what_it_can_carry() {
    let mut game = hunting(&[at(20, 60), at(120, 60)]);
    game.rules.uprising.run_speed = 384;
    game.rules.uprising.dawdle = 1;
    let stock = &mut game.colony.holding_mut(RIVAL).stock;
    *stock = [1, 5, 2, 5];
    let mut events = game.step(&[(YOU, Input::Walk(None))]);
    let ways = uprising(&mut game).loose.iter().map(|human| human.way);
    let sides = [Some(Direction::West), Some(Direction::East)];
    assert!(ways.into_iter().all(|way| sides.contains(&way)));
    while uprising(&mut game).hunter().is_some() {
        events.extend(game.step(&[]));
    }
    let gone: Vec<_> = events
        .into_iter()
        .filter(|event| matches!(event, Event::Escaped { .. }))
        .collect();
    let escaped = |good, units| Event::Escaped {
        owner: RIVAL,
        hunter: YOU,
        good,
        units,
    };
    // The first of two that are level, and then the largest.
    assert_eq!(gone, [escaped(Good::Power, 3), escaped(Good::Nepeta, 3)]);
    assert_eq!(self::stock(&game, RIVAL), [1, 2, 2, 2]);
    let haul = uprising(&mut game).hauls[1];
    assert_eq!(haul.taken, [0, 3, 0, 3]);
}

#[test]
fn someone_with_nothing_loses_nothing_more() {
    let mut game = hunting(&[at(72, 40)]);
    game.colony.holding_mut(RIVAL).stock = [0; 4];
    hunt(&mut game).clock = Clock::Running(1);
    let events = game.step(&[]);
    let escaped = Event::Escaped {
        owner: RIVAL,
        hunter: YOU,
        good: Good::Rations,
        units: 0,
    };
    assert_eq!(events, [escaped]);
    assert_eq!(stock(&game, RIVAL), [0; 4]);
}

#[test]
fn a_human_swerves_round_a_cat_that_comes_close() {
    let run = |cat| {
        let mut game = hunting(&[at(60, 40)]);
        game.rules.uprising.run_speed = 384;
        uprising(&mut game).loose[0].way = Some(Direction::East);
        hunt(&mut game).at = cat;
        game.step(&[(YOU, Input::Walk(None))]);
        let to = uprising(&mut game).loose[0].at;
        (to.x - 60 * SUBPIXELS, to.y - 40 * SUBPIXELS)
    };
    assert_eq!(run(at(80, 40)), (384, 0), "too far to mind");
    let (_, down) = run(at(68, 36));
    assert!(down > 0, "away from a cat above");
    let (_, up) = run(at(68, 44));
    assert!(up < 0, "away from a cat below");
}

#[test]
fn nobody_shops_or_walks_but_the_hunter() {
    let mut game = hunting(&[at(20, 20)]);
    game.rules.uprising.dawdle = u16::MAX;
    let before = game.colony.clone();
    for input in [Input::Act, Input::Overwork, Input::Incite] {
        game.step(&[(RIVAL, input), (YOU, Input::Overwork)]);
    }
    game.step(&[(RIVAL, Input::Walk(Some(Direction::East)))]);
    assert_eq!(hunt(&mut game).at, at(72, 40));
    assert_eq!(game.colony, before);
}

#[test]
fn the_report_stays_until_the_one_person_goes_on() {
    let mut game = risen(2, YOU);
    until(&mut game, is_report);
    idle(&mut game, 1000);
    assert!(is_report(&game.phase));
    game.step(&[(YOU, Input::Act)]);
    assert!(matches!(game.phase, Phase::Happening { .. }), "as ever");
}

#[test]
fn it_leaves_a_calm_colony_and_humans_at_twice_the_price_for_a_round() {
    let mut game = risen(2, YOU);
    for human in game.colony.humans_mut() {
        human.plotting = Plotting::Incited;
    }
    assert_eq!(game.colony.mood, Mood::Furious);
    until(&mut game, is_report);
    game.step(&[(YOU, Input::Act)]);
    assert_eq!(game.colony.mood, Mood::Calm);
    assert!(!game.colony.plots.iter().any(Plot::is_plotting));
    assert!(!game.colony.plots.iter().any(Plot::is_incited));
    // What production adds: two at work, and what they went without.
    assert!((1000..2500).contains(&game.secrets.unrest));
    // In the auctions it is the next round's.
    let mut prices = Vec::new();
    for _ in 0..3 {
        prices.push(game.colony.human_price);
        until(&mut game, |phase| matches!(phase, Phase::Standings { .. }));
        prices.push(game.colony.human_price);
        game.secrets.unrest = 0;
        game.step(&[(YOU, Input::Act)]);
    }
    assert_eq!(prices, [160, 160, 160, 80, 80, 80]);
}

#[test]
fn the_humans_keep_score_and_nobody_hears_of_it_before_the_end() {
    let mut game = hunting(&[at(20, 20), at(30, 30)]);
    game.rules.rounds = 1;
    game.colony.holding_mut(RIVAL).stock = [0, 0, 2, 0];
    hunt(&mut game).clock = Clock::Running(1);
    let mut escapes = 0;
    while game.phase != Phase::Over {
        assert_eq!(game.view(YOU).humans, None);
        let events = game.step(&[(YOU, Input::Act)]);
        let is_escape = |event: &&Event| matches!(event, Event::Escaped { .. });
        escapes += events.iter().filter(is_escape).count();
    }
    assert_eq!(escapes, 2);
    let humans = game.view(RIVAL).humans.expect("it is over");
    // The second found nothing left to take.
    assert_eq!((humans.escaped, humans.taken), (2, 2));
    let each = i32::from(game.rules.standings.escapee);
    let goods = 2 * game.colony.prices[Good::Alloy as usize];
    assert_eq!((humans.worth.goods, humans.worth.humans), (goods, 2 * each));
    assert_eq!(humans.worth.total(), goods + 2 * each);
}

#[test]
fn the_humans_stand_below_whoever_they_are_level_with() {
    let places = [1201, 1200, 701, 700, 0].map(|humans| {
        let mut crowd = Crowd::default();
        crowd.worth.humans = humans;
        crowd.place([700, 1200, 700, 100])
    });
    assert_eq!(places, [0, 1, 1, 3, 4]);
}

#[test]
fn what_is_stolen_counts_for_the_humans_too() {
    let mut game = rushing(0, &[]);
    let stolen = Event::Stolen {
        seat: YOU,
        good: Good::Alloy,
        units: 1,
    };
    game.secrets.loot.hear(&[stolen, stolen, Event::Rose(3)]);
    let loot = game.secrets.loot;
    assert_eq!((loot.escaped, loot.stock), (0, [0, 0, 2, 0]));
}

#[test]
fn a_human_costs_what_the_colony_says() {
    let mut game = rushing(0, &[]);
    begin(&mut game);
    game.colony.human_price = 160;
    your_turn_at(&mut game, Place::Port(Room::Depot.area().middle()));
    game.colony.holding_mut(YOU).credits = 159;
    let refusal = game.step(&[(YOU, Input::Act)]);
    assert_eq!(refusal, [refused(Refusal::TooDear)]);
    game.colony.holding_mut(YOU).credits = 161;
    game.step(&[(YOU, Input::Act)]);
    assert_eq!(game.colony.holding(YOU).credits, 1);
}

#[test]
fn bots_catch_about_60_percent_and_the_more_the_harder_they_play() {
    let caught = |difficulty| {
        let rules = Rules::standard().played(difficulty, Mode::Standard);
        let hunts = (0..60).map(|seed| {
            let mut game = risen(8, RIVAL);
            game.chance.uprising = Dice::new(seed, 10);
            let bot = |seat| Bot::new(Temper::Steward, seat, &rules, seed);
            let mut bots = SeatId::ALL.map(bot);
            while !is_report(&game.phase) {
                let press = |bot: &mut Bot| Some((bot.seat(), bot.input(&game.view(bot.seat()))?));
                let inputs: Vec<_> = bots.iter_mut().filter_map(press).collect();
                game.step(&inputs);
            }
            let hauls = uprising(&mut game).hauls;
            hauls
                .iter()
                .map(|haul| usize::from(haul.caught))
                .sum::<usize>()
        });
        hunts.sum::<usize>() * 100 / (60 * 8)
    };
    let shares = Difficulty::ALL.map(caught);
    let [lenient, standard, ruthless] = shares;
    assert!(lenient < standard && standard < ruthless, "{shares:?}");
    assert!((50..70).contains(&standard), "{shares:?}");
}
