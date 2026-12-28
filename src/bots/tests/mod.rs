//! The bots' tests: what each temper does, and what games full of them look
//! like.

mod edge;
mod hearing;
mod land;
mod power;
mod sale;

use super::*;
use crate::sim::{
    CREDIT, ColonyEvent, Deed, Event, Gain, Game, Good, Haul, Lot, PlotId, ProductionRules, SEATS,
    Seat, Side, Stage, Terrain, Uprising, Worker, World, WorldId,
};

const BOT: SeatId = SeatId(1);

fn game(seed: u64) -> Game {
    let seats = [Seat::Bot; SEATS];
    Game::new(
        Rules::standard(),
        &World::of(WorldId::Temperate),
        seats,
        seed,
    )
}

/// The auction a view shows.
fn market(view: &mut View) -> &mut Market {
    match &mut view.phase {
        Phase::Auction(market) => market,
        other => panic!("{other:?}"),
    }
}

/// A Rations auction where the bot needs 4 and has `stock` on the side it
/// wants, and nobody else has an offer.
fn auction(side: Side, stock: i32) -> View {
    let mut game = game(7);
    while !matches!(game.view(BOT).phase, Phase::Auction(_)) {
        game.step(&[]);
    }
    let mut view = game.view(BOT);
    let market = market(&mut view);
    market.price = 30;
    (market.low, market.high) = (18 * CREDIT, 42 * CREDIT);
    market.store_sells = market.high;
    (market.stage, market.stage_ticks) = (Stage::Auction(400), 400);
    for trader in &mut market.traders {
        (trader.side, trader.line) = (Side::Buy, market.low - CREDIT);
    }
    let trader = &mut market.traders[usize::from(BOT.0)];
    (trader.side, trader.stock, trader.credits) = (side, stock, 1000);
    trader.need = 4;
    if side == Side::Sell {
        trader.line = market.high + CREDIT;
    }
    view
}

fn choice(temper: Temper, view: &View) -> Choice {
    let mut bot = Bot::new(temper, BOT, &Rules::standard(), 7);
    bot.input(view);
    bot.seen.expect("it looked").0
}

#[test]
fn each_temper_makes_its_own_choice() {
    let short = auction(Side::Buy, 2);
    let ahead = i32::from(Rules::standard().bots.stock_ahead);
    let fed = auction(Side::Buy, 4 + ahead);
    let rich = auction(Side::Sell, 9);
    let choices = |temper| [&short, &fed, &rich].map(|view| choice(temper, view));
    let (fill, hoard, sell) = (Choice::Fill, Choice::Hoard, Choice::Sell);
    let (provoke, rest) = (Choice::Provoke, Choice::Rest);
    assert_eq!(choices(Temper::Steward), [fill, rest, sell]);
    assert_eq!(choices(Temper::Monopolist), [fill, hoard, sell]);
    assert_eq!(choices(Temper::Agitator), [provoke, provoke, sell]);
    let next = auction(Side::Buy, 4);
    assert_eq!(choice(Temper::Steward, &next), fill, "for its next human");
    let mut last = next;
    last.colony.round = Rules::standard().rounds;
    assert_eq!(choice(Temper::Steward, &last), rest, "there is none");
    let mut late = short;
    market(&mut late).stage = Stage::Auction(200);
    assert_eq!(choice(Temper::Agitator, &late), fill, "hungry in the end");
    let bought_enough = auction(Side::Buy, 9);
    assert_eq!(
        choice(Temper::Steward, &bought_enough),
        rest,
        "no changing side"
    );
}

#[test]
fn a_bot_has_a_new_whim_each_auction_and_keeps_it_till_the_next() {
    let rules = Rules::standard();
    let mut bot = Bot::new(Temper::Steward, BOT, &rules, 7);
    let open = auction(Side::Buy, 2);
    let mut next = open.clone();
    market(&mut next).lot = Lot::Good(Good::Power);
    let mut whims = Vec::new();
    for _ in 0..20 {
        bot.input(&open);
        whims.push(bot.whim);
        let mut later = open.clone();
        later.tick += 100;
        bot.input(&later);
        assert_eq!(bot.whim, whims[whims.len() - 1]);
        bot.input(&next);
    }
    let most = i32::from(rules.bots.whim);
    assert!(whims.iter().all(|whim| (whim - 100).abs() <= most));
    assert!(whims.iter().any(|whim| *whim != whims[0]), "{whims:?}");
}

#[test]
fn a_bot_that_must_buy_declares_it_and_one_with_plenty_declares_a_sale() {
    for (stock, way) in [(0, Direction::South), (9, Direction::North)] {
        let mut view = auction(Side::Buy, stock);
        market(&mut view).stage = Stage::Declare(40);
        let mut bot = Bot::new(Temper::Steward, BOT, &Rules::standard(), 7);
        assert_eq!(bot.input(&view), Some(Input::Walk(Some(way))));
        view.walking = Some(way);
        assert_eq!(bot.input(&view), None, "the key is already down");
    }
}

/// Plays a bot by itself against a frozen market, moving only its own line,
/// and returns every price it stood at.
fn lines(temper: Temper, mut view: View, ticks: u64) -> Vec<i32> {
    let mut bot = Bot::new(temper, BOT, &Rules::standard(), 7);
    let mut lines = Vec::new();
    for _ in 0..ticks {
        view.tick += 1;
        if let Some(Input::Walk(way)) = bot.input(&view) {
            view.walking = way;
        }
        let climb = view.walking.map_or(0, |way| -way.axes().1);
        let trader = &mut market(&mut view).traders[usize::from(BOT.0)];
        trader.line += climb * 111;
        lines.push(trader.line);
    }
    lines
}

#[test]
fn the_agitator_climbs_close_to_a_deal_and_backs_away_without_one() {
    let lines = lines(Temper::Agitator, auction(Side::Buy, 4), 400);
    let red = 42 * CREDIT;
    let highest = *lines.iter().max().unwrap();
    assert!(
        (red - 3 * CREDIT..red - CREDIT).contains(&highest),
        "{highest}"
    );
    let peak = lines.iter().position(|line| *line == highest).unwrap();
    let lowest_after = *lines[peak..].iter().min().unwrap();
    assert!(lowest_after < highest - 5 * CREDIT, "it backed away");
    assert!(
        lines[peak..]
            .iter()
            .skip_while(|line| **line > lowest_after)
            .any(|line| *line > highest - 2 * CREDIT),
        "and came back"
    );
}

#[test]
fn no_bot_offers_more_than_a_unit_is_worth_to_it() {
    for temper in Temper::ALL {
        for (side, stock) in [(Side::Buy, 2), (Side::Buy, 4), (Side::Sell, 9)] {
            let view = auction(side, stock);
            let mut bot = Bot::new(temper, BOT, &Rules::standard(), 7);
            bot.input(&view);
            let sight = bot.seen.expect("it looked").1;
            // A step's overshoot, and the slack it walks with. One that asks
            // more than the market shows waits just outside it.
            let near = CREDIT;
            for line in lines(temper, view, 300) {
                match side {
                    Side::Buy if bot.seen.is_some_and(|it| it.0 == Choice::Provoke) => {}
                    Side::Buy => assert!(line <= sight.buy_up_to.max(17 * CREDIT) + near),
                    Side::Sell => assert!(line >= sight.sell_down_to.min(43 * CREDIT) - near),
                }
            }
        }
    }
}

/// Four bots playing a game, a tick at a time.
struct Table {
    game: Game,
    bots: [Bot; SEATS],
}

impl Table {
    fn new(rules: Rules, seed: u64) -> Self {
        Self::on(WorldId::Temperate, rules, seed)
    }

    fn on(id: WorldId, rules: Rules, seed: u64) -> Self {
        let world = World::of(id);
        let bots = SeatId::ALL.map(|seat| {
            let temper = Temper::ALL[(seed as usize + usize::from(seat.0)) % Temper::ALL.len()];
            Bot::new(temper, seat, &rules, seed)
        });
        let game = Game::new(rules, &world, [Seat::Bot; SEATS], seed);
        Self { game, bots }
    }

    fn tick(&mut self) -> Vec<Event> {
        let mut inputs = Vec::new();
        for bot in &mut self.bots {
            let view = self.game.view(bot.seat());
            let input = bot.input(&view);
            let is_key = input.is_some_and(|input| !matches!(input, Input::Walk(_)));
            let is_rash = is_key && view.walking.is_some();
            assert!(!is_rash, "it stops before it presses the key");
            inputs.extend(input.map(|input| (bot.seat(), input)));
        }
        self.game.step(&inputs)
    }
}

/// Plays games of four bots for nine rounds each, with what happened in them
/// and how they ended.
fn bot_games(seeds: std::ops::Range<u64>) -> Vec<(Vec<Event>, Colony)> {
    let play = |seed: u64| {
        let mut table = Table::new(Rules::standard(), seed);
        let mut events = Vec::new();
        loop {
            let happened = table.tick();
            let is_closed = happened.contains(&Event::RoundClosed);
            events.extend(happened);
            let colony = table.game.view(BOT).colony;
            if is_closed && colony.round == 9 {
                return (events, colony);
            }
        }
    };
    seeds.map(play).collect()
}

/// What an event adds to all the traders' credits, and to all they have of
/// the good being auctioned, or of Alloy for an upgrade.
fn gains(event: &Event, before: &View) -> (i32, i32) {
    let rules = Rules::standard();
    let Rules { turn, events, .. } = &rules;
    let colony = &before.colony;
    match *event {
        Event::Did { deed, .. } => match deed {
            Deed::Buy => (-colony.human_price, 0),
            Deed::Equip(_) => {
                let turn = before.phase.turn().expect("it is done on a turn");
                (-turn.outfit_price(colony, &rules), 0)
            }
            Deed::Survey => (-i32::from(turn.survey_price), 0),
            Deed::Upgrade => {
                let had = before.phase.turn().expect("it is done on a turn").hands;
                let takes = turn.next_visit(had.upgrades());
                (0, -takes.expect("there is a next visit"))
            }
            _ => (0, 0),
        },
        Event::Won { credits, .. }
        | Event::Salvaged { credits, .. }
        | Event::Interest { credits, .. } => (credits, 0),
        Event::Stolen { units, .. } | Event::Fed { units, .. } => (0, -units),
        Event::Happened(ColonyEvent::UnionDrive) => {
            let dues = i32::from(events.dues);
            let pays = |seat| {
                let humans = colony.jobs(seat).count() as i32;
                humans.min(colony.holding(seat).credits / dues) * dues
            };
            (-SeatId::ALL.map(pays).iter().sum::<i32>(), 0)
        }
        Event::Auctioned {
            won: Some((_, price)),
            ..
        } => (-price, 0),
        Event::Traded {
            buyer,
            seller,
            price,
        } => {
            let (bought, sold) = (i32::from(buyer.is_some()), i32::from(seller.is_some()));
            ((sold - bought) * price, bought - sold)
        }
        _ => (0, 0),
    }
}

/// The least and the most that all the traders' units of `good` can change by
/// in a tick, where `traded` is what its deals came to.
fn stock_change(
    (before, after): (&View, &View),
    (good, traded): (Good, i32),
    rules: &ProductionRules,
) -> (i32, i32) {
    match (&before.phase, &after.phase) {
        // The harvest is what the plots showed, once all of it has.
        (Phase::Production(before), Phase::Production(now))
            if before.reading.is_none() && now.reading.is_some() =>
        {
            let plots = after.colony.plots.iter();
            let on_it = plots.filter(|plot| plot.job() == Some(good));
            let made = on_it.map(|plot| i32::from(plot.produced)).sum();
            (made, made)
        }
        (Phase::Production(_), _) => (0, 0),
        (Phase::Turn(_) | Phase::Happening { .. }, _) if good == Good::Alloy => (traded, traded),
        (Phase::Uprising(before), Phase::Uprising(after)) => {
            let all = |part: &dyn Fn(&Haul) -> i32| {
                let sum = |it: &Uprising| it.hauls.iter().map(part).sum::<i32>();
                sum(after) - sum(before)
            };
            let made = if good == Good::Rations {
                all(&|haul| haul.rations)
            } else {
                0
            };
            let change = made - all(&|haul| haul.taken[good as usize]);
            (change, change)
        }
        (_, Phase::Production(_)) => {
            let need = SeatId::ALL.map(|seat| before.colony.need(seat, good, rules));
            (-need.iter().sum::<i32>(), 0)
        }
        (Phase::Auction(market), _) if market.lot == Lot::Good(good) => (traded, traded),
        (Phase::Standings { .. } | Phase::Departure(_), _) if good == Good::Nepeta => {
            (traded, traded)
        }
        _ => (0, 0),
    }
}

/// What befell the trader whose turn has just begun, in credits and units of each
/// good.
fn befallen(game: &Game, before: &View, after: &View) -> (i32, [i32; 4]) {
    let seat = |view: &View| view.phase.turn().map(|turn| turn.seat);
    let mut goods = [0; 4];
    let Some(now) = seat(after).filter(|now| seat(before) != Some(*now)) else {
        return (0, goods);
    };
    let own = game.view(now).phase;
    let incident = own.turn().and_then(|turn| turn.incident);
    match incident.map(|incident| incident.gain) {
        Some(Gain::Credits(credits)) => return (credits.into(), goods),
        Some(Gain::Goods(good, units)) => goods[good as usize] = units.into(),
        Some(Gain::Human(_)) | None => {}
    }
    (0, goods)
}

#[test]
fn every_credit_and_every_unit_is_accounted_for() {
    let credits = |view: &View| -> i32 { view.colony.holdings.iter().map(|it| it.credits).sum() };
    let stock = |view: &View, good: Good| -> i32 {
        let holdings = &view.colony.holdings;
        holdings.iter().map(|it| it.stock[good as usize]).sum()
    };
    let mut uprisings = 0;
    for seed in 0..14 {
        let mut rules = Rules::standard();
        if seed % 2 == 0 {
            // Up in arms over nothing.
            rules.uprising.from = -2500;
        }
        let world = WorldId::ALL[seed as usize / 2 % WorldId::ALL.len()];
        let mut table = Table::on(world, rules.clone(), seed);
        let rules = rules.on(&World::of(world));
        let mut before = table.game.view(BOT);
        while before.colony.round < 7 {
            let events = table.tick();
            let after = table.game.view(BOT);
            // The last turn's drink is paid before the union asks for its dues.
            let mut then = before.clone();
            for event in &events {
                if let Event::Won { seat, credits } = event {
                    then.colony.holdings[usize::from(seat.0)].credits += credits;
                }
            }
            let gained = events.iter().map(|event| gains(event, &then));
            uprisings += usize::from(events.iter().any(|it| matches!(it, Event::Rose(_))));
            let (paid, traded) = gained.fold((0, 0), |all, one| (all.0 + one.0, all.1 + one.1));
            let (befell, goods) = befallen(&table.game, &before, &after);
            let gained = credits(&after) - credits(&before);
            assert_eq!(gained, paid + befell, "{events:?}");
            for good in Good::ALL {
                let change = stock(&after, good) - stock(&before, good) - goods[good as usize];
                let (least, most) =
                    stock_change((&before, &after), (good, traded), &rules.production);
                assert!((least..=most).contains(&change), "{good:?}: {events:?}");
            }
            before = after;
        }
    }
    assert!(uprisings > 5, "{uprisings} uprisings");
}

#[test]
fn bots_claim_land_put_humans_on_it_and_trade_with_each_other() {
    let games = bot_games(0..24);
    let count = |is_one: &dyn Fn(&Event) -> bool| {
        let events = games.iter().flat_map(|(events, _)| events);
        events.filter(|event| is_one(event)).count()
    };
    let rounds = games.len() * 9;
    assert_eq!(count(&|it| matches!(it, Event::Claimed { .. })), rounds * 4);
    assert_eq!(count(&|it| matches!(it, Event::Strayed(_))), 0);
    let turns = (rounds - count(&|it| matches!(it, Event::Rose(_)))) * 4;
    assert_eq!(count(&|it| matches!(it, Event::Won { .. })), turns);
    let refused = count(&|it| matches!(it, Event::Refused { .. }));
    assert!(refused < rounds, "only for plots lost: {refused}");

    let sales = count(&|it| matches!(it, Event::Auctioned { .. }));
    let sold = count(&|it| matches!(it, Event::Auctioned { won: Some(_), .. }));
    assert!(sold * 10 > sales * 8, "{sold} of {sales} plots sold");

    let mut jobs = [0; 4];
    for (events, colony) in &games {
        for seat in SeatId::ALL {
            let is_theirs = |event: &&Event| matches!(event, Event::Auctioned { won: Some((by, _)), .. } if *by == seat);
            let bought = events.iter().filter(is_theirs).count();
            assert_eq!(colony.land(seat), 9 + bought);
            for job in colony.jobs(seat) {
                jobs[job as usize] += 1;
            }
        }
    }
    let placed: i32 = jobs.iter().sum();
    let plots = (games.len() * 36 + sold) as i32;
    // Those won at the end stay empty, as a human no longer pays there, and so do
    // many that an uprising emptied.
    assert!(placed * 10 > plots * 3, "{placed} of {plots} at work");
    assert!(jobs.iter().all(|job| *job > 0), "{jobs:?}");

    let traded = count(&|it| matches!(it, Event::Traded { .. }));
    let between = count(&|it| {
        let is_trade = |buyer: &Option<_>, seller: &Option<_>| buyer.is_some() && seller.is_some();
        matches!(it, Event::Traded { buyer, seller, .. } if is_trade(buyer, seller))
    });
    assert!(
        between * 5 > traded,
        "{between} of {traded} between players"
    );
}

#[test]
fn bots_find_their_way_from_a_base_at_the_edge() {
    for id in WorldId::ALL {
        let mut table = Table::on(id, Rules::standard(), 3);
        let mut events = Vec::new();
        while table.game.view(BOT).colony.round < 4 {
            events.extend(table.tick());
        }
        let placed = |event: &Event| {
            matches!(
                event,
                Event::Did {
                    deed: Deed::Place,
                    ..
                }
            )
        };
        let placed = events.iter().filter(|event| placed(event)).count();
        assert!(placed >= 9, "{}: {placed} placed", id.name());
        let is_lost = |event: &Event| matches!(event, Event::Strayed(_));
        assert!(!events.iter().any(is_lost), "{}", id.name());
    }
}
