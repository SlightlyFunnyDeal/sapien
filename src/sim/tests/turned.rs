//! Views and events with the seats counted from another one.

use std::fmt::Write;

use super::*;
use crate::bots::{Bot, Temper};

/// Every phase there is, for what a whole game went through.
fn name(phase: &Phase) -> &'static str {
    match phase {
        Phase::Arrival(_) | Phase::Departure(_) => "flight",
        Phase::Standings { .. } => "standings",
        Phase::LandRush(_) => "rush",
        Phase::Turn(_) => "turn",
        Phase::Uprising(uprising) => match uprising.stage {
            UprisingStage::Outbreak(_) => "outbreak",
            UprisingStage::Hunt(_) => "hunt",
            UprisingStage::Dust(_) => "dust",
            UprisingStage::Report { .. } => "report",
        },
        Phase::Happening { .. } => "event",
        Phase::Production(_) => "production",
        Phase::Auction(market) => match market.lot {
            Lot::Good(_) => "auction",
            Lot::Plot(_) => "sale",
        },
        Phase::Over => "over",
    }
}

/// What is written of something, with every seat that is named in it counted from
/// `first`.
fn written(it: &impl std::fmt::Debug, first: SeatId) -> String {
    let text = format!("{it:?}");
    let mut parts = text.split("SeatId(");
    let mut turned = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let (seat, rest) = part.split_at(1);
        let seat = SeatId(seat.parse().unwrap());
        write!(turned, "{:?}{}", seat.counted_from(first), &rest[1..]).unwrap();
    }
    turned
}

/// Checks that the seat numbered `here` has in one phase what the one numbered `there` has in the
/// other, whose seats are counted from `first`.
fn compare_phase((one, here): (&Phase, usize), (other, there): (&Phase, usize), first: SeatId) {
    match (one, other) {
        (Phase::LandRush(one), Phase::LandRush(other)) => {
            assert_eq!(one.cursors[here], other.cursors[there]);
            assert_eq!(one.waits[here], other.waits[there]);
            assert_eq!(one.claims[here], other.claims[there]);
            assert_eq!(one.has_plot[here], other.has_plot[there]);
        }
        (Phase::Uprising(one), Phase::Uprising(other)) => {
            assert_eq!(one.hauls[here], other.hauls[there]);
        }
        (Phase::Auction(one), Phase::Auction(other)) => {
            assert_eq!(one.traders[here], other.traders[there]);
            let leader = one
                .leader()
                .map(|(who, bid)| (who.counted_from(first), bid));
            assert_eq!(other.leader(), leader);
        }
        _ => {}
    }
}

/// Checks that every seat has in `turned` what it has in `view`.
fn compare(view: &View, turned: &View, first: SeatId) {
    let there = |seat: SeatId| usize::from(seat.counted_from(first).0);
    let ranking = view.colony.ranking().map(|seat| seat.counted_from(first));
    assert_eq!(turned.colony.ranking(), ranking);
    for seat in SeatId::ALL {
        let (here, there) = (usize::from(seat.0), there(seat));
        assert_eq!(view.people[here], turned.people[there]);
        assert_eq!(view.ready[here], turned.ready[there]);
        assert_eq!(view.colony.cats[here], turned.colony.cats[there]);
        assert_eq!(view.colony.holdings[here], turned.colony.holdings[there]);
        compare_phase((&view.phase, here), (&turned.phase, there), first);
    }
    let land = |view: &View, first| written(&(&view.colony.plots, view.colony.order), first);
    assert_eq!(land(turned, SeatId::FIRST), land(view, first));
    let named = |phase: &Phase, first| match phase {
        Phase::Turn(turn) => written(turn, first),
        Phase::Uprising(uprising) => written(&(&uprising.stage, &uprising.loose), first),
        Phase::Auction(market) => written(&(market.meeting, market.first), first),
        _ => String::new(),
    };
    let theirs = named(&turned.phase, SeatId::FIRST);
    assert_eq!(theirs, named(&view.phase, first));
}

#[test]
fn every_seat_has_the_same_whichever_the_seats_are_counted_from() {
    let mut rules = Rules::standard();
    rules.unrest.start = 6000;
    rules.market.sale.one_in = 1;
    let world = World::of(WorldId::Temperate);
    // Bots play for the two people.
    let seats = [PERSON, Seat::Bot, Seat::Bot, PERSON];
    let mut game = Game::new(rules.clone(), &world, seats, 7);
    let tempers = Temper::ALL.into_iter().cycle();
    let seats = SeatId::ALL.into_iter().zip(tempers);
    let mut bots: Vec<_> = seats
        .map(|(seat, temper)| Bot::new(temper, seat, &rules, 7))
        .collect();
    let mut seen: Vec<&str> = Vec::new();
    while game.phase != Phase::Over {
        let mut inputs = Vec::new();
        for bot in &mut bots {
            let input = bot.input(&game.view(bot.seat()));
            inputs.extend(input.map(|input| (bot.seat(), input)));
        }
        // One of the two reads fast.
        if game.tick.is_multiple_of(50) {
            inputs.push((SeatId(3), Input::Act));
        }
        let events = game.step(&inputs);
        let is_new = !seen.contains(&name(&game.phase));
        for (at, first) in SeatId::ALL.into_iter().enumerate() {
            for event in &events {
                let turned = written(&event.turned_to(first), SeatId::FIRST);
                assert_eq!(turned, written(event, first));
            }
            // Comparing takes a while, so most ticks are looked at from one seat only.
            if is_new || game.tick % 4 == at as u64 {
                let view = game.view(first);
                compare(&view, &view.clone().turned_to(first), first);
            }
        }
        if is_new {
            seen.push(name(&game.phase));
        }
    }
    seen.sort_unstable();
    let all =
        "auction dust event flight hunt outbreak over production report rush sale standings turn";
    assert_eq!(seen.join(" "), all, "the game went through everything");
}

#[test]
fn of_two_who_are_level_the_same_one_is_first_on_every_screen() {
    let mut game = game();
    for seat in SeatId::ALL {
        game.colony.holding_mut(seat).standing = 500;
    }
    for first in SeatId::ALL {
        let ranking = game.view(first).turned_to(first).colony.ranking();
        assert_eq!(ranking[0], SeatId::FIRST.counted_from(first));
    }
    let mut market = Market::sell(PlotId(3), &game.colony, &game.rules.market);
    for trader in &mut market.traders {
        trader.line = market.low;
    }
    let there = market.leader().unwrap();
    assert_eq!(there.0, SeatId::FIRST);
    game.phase = Phase::Auction(market);
    for first in SeatId::ALL {
        let Phase::Auction(market) = game.view(first).turned_to(first).phase else {
            panic!("the sale is on");
        };
        assert_eq!(
            market.leader().unwrap().0,
            SeatId::FIRST.counted_from(first)
        );
    }
}

#[test]
fn a_seat_the_game_does_not_have_is_counted_without_a_crash() {
    assert_eq!(SeatId(2).counted_from(SeatId(3)), SeatId(3));
    assert_eq!(SeatId(9).counted_from(SeatId(200)), SeatId(1));
    let view = game().view(SeatId(9));
    assert_eq!(view.clone().turned_to(SeatId(9)), view.turned_to(SeatId(1)));
}
