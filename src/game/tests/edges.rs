//! What each race is good at, as the screen tells it.

use super::manual::opened;
use super::portrait::are_ears_up;
use super::*;
use crate::game::Effect;
use crate::game::auction::shown;
use crate::game::letters::{Alphabet, wrapped};
use crate::game::manual::{Topic, race};
use crate::sim::{Cause, Clock, ColonyEvent, Gain, Hands, Incident, Race, Room, Side, credits};

/// The rules with this race's edge for an Orange, as your cat is one.
fn as_race(race: Race) -> Rules {
    let mut rules = Rules::standard();
    rules.races[0] = *rules.edge(race);
    rules
}

fn played(rules: Rules, size: TerminalSize) -> App {
    ruled_app(rules, Duration::ZERO, size, 7)
}

#[test]
fn every_race_says_what_it_is_good_at_in_a_line_that_fits() {
    let rules = Rules::standard();
    for it in Race::ALL {
        let line = race(it, &rules);
        assert!(line.starts_with(it.name()), "{line}");
        assert!(line.len() < SMALLEST.cols.into(), "{line}");
        assert!(wrapped(&line, LARGE.cols.into()).len() <= 2, "{line}");
        assert!(Alphabet::Heavy.is_drawable(&line), "{line}");
        assert!(!line.contains(['{', '}']) && !line.contains(" 0"), "{line}");
        let pages = [Topic::Races, Topic::MoreRaces].map(|topic| topic.text((&rules, &rules)));
        assert!(pages.concat().contains(&line), "the manual has it: {line}");
    }
    // Lines and what the outfitters say take these for granted.
    let outfits = rules.edge(Race::Calico).outfits.unwrap();
    assert!(outfits.first > 0 && outfits.next == 0);
    let [.., alloy, nepeta] = rules.edge(Race::MaineCoon).grows;
    assert_eq!(alloy, nepeta);
    let mut rules = rules;
    rules.races[Race::Siamese as usize].store = 7;
    assert!(race(Race::Siamese, &rules).contains("pays 7% more and charges 7% less"));
}

#[test]
fn the_choice_says_it_and_the_manual_opens_there() {
    for size in [SMALLEST, LARGE] {
        let mut app = title_app(Rules::standard(), Duration::ZERO, size, 7);
        press_key(&mut app, character(' '));
        press_key(&mut app, character(' '));
        assert_eq!(opened(&mut app), Topic::Races);
        press_key(&mut app, Key::ArrowDown);
        press_key(&mut app, Key::ArrowRight);
        app.update();
        assert!(says(&mut app, "5% interest"));
        assert_eq!(opened(&mut app), Topic::Races);
        press_key(&mut app, Key::ArrowRight);
        app.update();
        assert!(says(&mut app, "Outfits cost 10"));
        assert_eq!(opened(&mut app), Topic::MoreRaces);
    }
}

/// An app at the start of your first turn that `is_it`, the cues kept.
pub(super) fn turned(rules: Rules, size: TerminalSize, is_it: fn(&Turn) -> bool) -> App {
    let mut app = played(rules, size);
    super::cue::listen(&mut app);
    until_your_turn(&mut app);
    while !is_it(&your_turn(&app)) {
        run_until(&mut app, |phase| matches!(phase, Phase::Standings { .. }));
        until_your_turn(&mut app);
    }
    updates(&mut app, 2);
    app
}

#[test]
fn a_box_says_the_brain_cell_is_yours_and_what_it_shows() {
    for size in [SMALLEST, LARGE] {
        let mut rules = as_race(Race::Orange);
        rules.races[0].mind.as_mut().unwrap().one_in = 1;
        rules.incidents.chance = 0;
        let mut app = turned(rules, size, |turn| turn.mind.is_some());
        assert!(on_the_box(&mut app, "The brain cell is"));
        assert!(on_the_box(&mut app, "50%"));
        assert!(are_ears_up(&mut app));
        let unrest = your_turn(&app).mind.unwrap();
        assert!(on_the_box(&mut app, &format!("stands at {unrest}.")));
        assert_eq!(super::cue::count(&app, Effect::GoodNews), 1);
        run_until(
            &mut app,
            |phase| matches!(phase, Phase::Turn(turn) if matches!(turn.clock, Clock::Running(_))),
        );
        app.update();
        assert!(!on_the_box(&mut app, "The brain cell is"));
    }
}

/// Has something bad befall you on every turn, as you are ahead of the others.
fn curse(rules: &mut Rules) {
    let vase = Incident {
        cause: Cause::Vase,
        gain: Gain::Credits(-40),
    };
    rules.races[0].purse = 3000;
    rules.incidents.chance = 1000;
    (rules.incidents.good, rules.incidents.bad) = (Vec::new(), vec![vase; 3 * SEATS]);
}

#[test]
fn the_brain_cell_and_bad_luck_share_a_box_that_sounds_like_the_bad_luck() {
    for size in [SMALLEST, LARGE] {
        let mut rules = as_race(Race::Orange);
        rules.races[0].mind.as_mut().unwrap().one_in = 1;
        curse(&mut rules);
        let is_it = |turn: &Turn| turn.mind.is_some() && turn.incident.is_some();
        let mut app = turned(rules, size, is_it);
        for text in [
            "The brain cell is",
            "stands at",
            "A vase stood",
            "You pay 40.",
        ] {
            assert!(on_the_box(&mut app, text), "{text}");
        }
        assert!(!are_ears_up(&mut app));
        let count = |effect| super::cue::count(&app, effect);
        assert_eq!([count(Effect::BadNews), count(Effect::GoodNews)], [1, 0]);
    }
}

#[test]
fn a_box_says_that_something_missed_a_void() {
    for size in [SMALLEST, LARGE] {
        let mut rules = as_race(Race::Void);
        curse(&mut rules);
        let mut app = turned(rules, size, |turn| turn.was_spared);
        assert!(on_the_box(&mut app, "find you."));
        assert!(are_ears_up(&mut app));
        assert!(!on_the_box(&mut app, "You pay"));
    }
}

#[test]
fn the_bank_s_payment_is_told_as_the_round_opens() {
    let mut rules = as_race(Race::Tuxedo);
    rules.rush.ticks = 40;
    let mut app = played(rules, SMALLEST);
    leave_table(&mut app);
    assert!(!says(&mut app, "The bank pays you"), "not in the first");
    run_until(&mut app, |phase| matches!(phase, Phase::Standings { .. }));
    let paid = view(&app).colony.holding(SEAT).credits * 5 / 100;
    leave_table(&mut app);
    app.update();
    let told = format!("The bank pays you {paid}.");
    assert!(says(&mut app, &told), "{told}");
    write_key(&mut app, Key::ArrowRight);
    updates(&mut app, 5);
    assert!(says(&mut app, &told), "walking does not take it away");
}

#[test]
fn the_store_s_prices_are_yours_and_a_rival_s_offer_is_theirs() {
    let numbers = |race| {
        let mut app = played(as_race(race), SMALLEST);
        leave_table(&mut app);
        run_to_bidding(&mut app);
        app.update();
        let market = market(&app);
        assert_eq!((credits(market.high), credits(market.low)), (28, 12));
        let frame = composed_frame(&app);
        let has = |text: &str| frame.contains(text);
        let says = [
            has("sells 25"),
            has("buys 13"),
            has("sells 28"),
            has("buys 12"),
        ];
        (market, says)
    };
    let (mut market, says) = numbers(Race::Siamese);
    assert_eq!(says, [true, true, false, false]);
    assert_eq!(numbers(Race::Void).1, [false, false, true, true]);
    let trader = market.traders[0];
    market.traders = [trader; SEATS];
    for trader in &mut market.traders {
        (trader.side, trader.line) = (Side::Buy, market.high);
    }
    let at = |market: &Market| [SEAT, SeatId(1)].map(|seat| shown(market, seat));
    assert_eq!(at(&market), [Some(25), Some(28)], "at the red line");
    market.traders[2].side = Side::Sell;
    assert_eq!(at(&market), [Some(28); 2], "a trader is there first");
    for trader in &mut market.traders {
        (trader.side, trader.line) = (Side::Sell, market.low);
    }
    assert_eq!(at(&market), [Some(13), Some(12)], "at the green line");
    market.traders[0].line += 2560;
    assert_eq!(shown(&market, SEAT), Some(credits(market.low) + 10));
}

#[test]
fn an_outfitter_asks_a_calico_for_less_and_then_for_nothing() {
    for size in [SMALLEST, LARGE] {
        let mut app = turned(as_race(Race::Calico), size, |_| true);
        super::port::walk_to(&mut app, Room::Depot);
        press_key(&mut app, character(' '));
        super::port::walk_to(&mut app, Room::Outfitter(Good::Alloy));
        app.update();
        assert!(says(&mut app, "Outfits for Alloy, 10 each."));
        if size == SMALLEST {
            assert!(composed_frame(&app).contains("ALLOY 10"));
        }
        press_key(&mut app, character(' '));
        super::port::walk_to(&mut app, Room::Outfitter(Good::Power));
        app.update();
        let hands = your_turn(&app).hands;
        assert!(matches!(hands, Hands::Human { job: Some(_), .. }));
        assert!(says(&mut app, "Yours is free"));
        if size == SMALLEST {
            assert!(composed_frame(&app).contains("POWER FREE"));
        }
    }
}

#[test]
fn the_base_has_your_price_too_when_nobody_has_a_turn() {
    let mut app = played(as_race(Race::Calico), SMALLEST);
    leave_table(&mut app);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    super::scenes::show(&mut app, ColonyEvent::HumanHoliday, &[], 50);
    let frame = composed_frame(&app);
    assert!(frame.contains("ALLOY 10"), "{frame}");
}
