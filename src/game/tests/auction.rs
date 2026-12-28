//! The auction on screen: keys in, the market and the composed frame out.

use super::*;
use crate::game::auction::{Sign, message};
use crate::game::play::{SEAT, name};
use crate::sim::{Good, Lot, Side};

/// An app with the first round's Rations auction just opened, with you on
/// `side`.
fn at_auction(lag: Duration, side: Side) -> App {
    let mut app = app_with_lag(lag);
    leave_table(&mut app);
    run_until(&mut app, |phase| matches!(phase, Phase::Auction(_)));
    let key = match side {
        Side::Buy => Key::ArrowDown,
        Side::Sell => Key::ArrowUp,
    };
    write_key(&mut app, key.clone());
    while matches!(market(&app).stage, Stage::Declare(_)) {
        app.update();
    }
    write_release(&mut app, key);
    updates(&mut app, 8);
    app
}

#[test]
fn the_auction_shows_prices_holdings_and_the_store() {
    let mut app = at_auction(Duration::ZERO, Side::Buy);
    write_key(&mut app, Key::ArrowUp);
    updates(&mut app, 30);
    insta::assert_snapshot!(composed_frame(&app));
}

#[test]
fn your_line_moves_as_late_as_the_game_is_away() {
    let frames_until_it_moves = |lag| {
        let mut app = at_auction(Duration::from_millis(lag), Side::Buy);
        write_key(&mut app, Key::ArrowUp);
        far::frames_until(&mut app, |app| market(app).trader(SEAT).line)
    };
    // Four ticks there and back, and a key waits for most of one in any game.
    assert_eq!([0, 200].map(frames_until_it_moves), [1, 4]);
}

#[test]
fn a_cat_stands_with_its_ears_at_its_bid_or_its_feet_at_its_ask() {
    let art = Art::standard();
    let boots = art.cat_palette(crate::sim::Cat::default());
    let boots = boots.iter().find(|(letter, _)| *letter == 'k').unwrap().1;
    for side in [Side::Buy, Side::Sell] {
        let mut app = at_auction(Duration::ZERO, side);
        let key = match side {
            Side::Buy => Key::ArrowUp,
            Side::Sell => Key::ArrowDown,
        };
        write_key(&mut app, key.clone());
        updates(&mut app, 25);
        write_release(&mut app, key);
        updates(&mut app, 3);
        let height = app.world().resource::<Play>().height(SEAT).0;
        assert!((0.1..0.9).contains(&height), "{side:?} at {height}");
        let line = 16 + (42.0 * (1.0 - height)) as u16;
        // Your column is 28 wide, after the store's 20.
        let feet = (0..80)
            .rev()
            .find(|y| (20..48).any(|x| pixel(&app, x, *y) == boots));
        let expected = match side {
            Side::Buy => line + CAT.1 as u16,
            Side::Sell => line - 1,
        };
        assert_eq!(feet, Some(expected), "{side:?}");
    }
}

#[test]
fn a_window_too_small_holds_the_game_and_forgets_space() {
    let mut app = app();
    app.insert_resource(TerminalSize::new(MINIMUM.0 - 1, MINIMUM.1));
    app.update();
    let held = view(&app);
    press_key(&mut app, character(' '));
    updates(&mut app, 5);
    assert_eq!(view(&app), held);
    let frame = composed_frame(&app);
    assert!(frame.contains("too small") && !frame.contains("ROUND"));
    app.insert_resource(SMALLEST);
    updates(&mut app, 3);
    let phase = view(&app).phase;
    assert!(
        matches!(phase, Phase::Standings { .. }),
        "the press went nowhere"
    );
    assert!(composed_frame(&app).contains("SUMMARY"));
}

#[test]
fn the_bottom_line_says_who_you_are_trading_with() {
    let app = at_auction(Duration::ZERO, Side::Buy);
    let (mut market, view) = (market(&app), view(&app));
    market.meeting = None;
    assert_eq!(message(&market, &view), "Walk up to raise your bid.");
    market.traders[0].side = Side::Sell;
    assert_eq!(message(&market, &view), "Walk down to lower your price.");
    market.traders[0].side = Side::Buy;
    market.store = 0;
    // It runs out of more than one good in a round.
    let sold_out = [Good::Rations, Good::Power, Good::Alloy].map(|good| {
        market.lot = Lot::Good(good);
        message(&market, &view)
    });
    assert!(
        sold_out
            .iter()
            .all(|it| it.starts_with("The store is sold out."))
    );
    assert!(sold_out[0] != sold_out[1] && sold_out[1] != sold_out[2]);
    assert_ne!(sold_out[2], sold_out[0]);
    market.is_off_world = true;
    assert!(message(&market, &view).contains("Off-world only buys."));
    // Each trader goes by the colour of their suit.
    let names = SeatId::ALL.map(|seat| name(seat, &view));
    assert_eq!(names, ["You", "Blue", "Green", "Purple"]);
}

#[test]
fn a_resize_between_rounds_redraws_the_hall_and_its_cats() {
    let second_auction = |mut app: App| {
        play_round(&mut app);
        app.insert_resource(LARGE);
        updates(&mut app, 3);
        press_key(&mut app, character(' '));
        run_until(&mut app, |phase| matches!(phase, Phase::Auction(_)));
        app.update();
        composed_buffer(&app).clone()
    };
    let always_large = second_auction(sized_app(Duration::ZERO, LARGE));
    assert_eq!(second_auction(app()), always_large);
}

#[test]
fn a_large_window_has_the_hall_s_signs_in_letters() {
    let mut app = sized_app(Duration::ZERO, LARGE);
    leave_table(&mut app);
    run_until(&mut app, |phase| matches!(phase, Phase::Auction(_)));
    updates(&mut app, 3);
    let frame = composed_frame(&app);
    assert!(
        !frame.contains("credits") && !frame.contains("store"),
        "no text"
    );
    let market = market(&app);
    let mut signs = app.world_mut().query::<(&Sign, &PixelBlock)>();
    for (sign, sprite) in signs.iter(app.world()) {
        // The letters stand on the floor's colour.
        let says = |text: &str, ink| contains(&sprite.rows, text, ink, 'f');
        match *sign {
            Sign::Store => assert!(says("STORE", 't') && says(&market.store.to_string(), 't')),
            Sign::Holdings(seat) => {
                let credits = market.trader(seat).credits.to_string();
                assert!(says(&credits, 'u'), "{seat:?}");
            }
            Sign::Price(_) => assert!(sprite.rows.is_empty(), "drawn beside the cats"),
            Sign::Sells | Sign::Buys => {}
        }
    }
}

/// How many pixels at the left of the hall, where the store is, have a colour.
fn at_the_store(app: &App, colour: Color) -> usize {
    let places = (0..20).flat_map(|x| (20..54).map(move |y| (x, y)));
    places.filter(|(x, y)| pixel(app, *x, *y) == colour).count()
}

#[test]
fn the_shelves_hold_a_crate_for_each_unit_the_store_has() {
    let mut app = at_auction(Duration::ZERO, Side::Buy);
    let green = Art::standard().jobs[Good::Rations as usize].colour.into();
    write_key(&mut app, Key::ArrowUp);
    let mut stocks = Vec::new();
    while matches!(&view(&app).phase, Phase::Auction(it) if it.lot == Lot::Good(Good::Rations)) {
        let stock = market(&app).store;
        assert_eq!(at_the_store(&app, green), 9 * stock.min(12) as usize);
        stocks.push(stock);
        app.update();
    }
    stocks.dedup();
    assert!(stocks.len() > 2, "you buy from the store: {stocks:?}");
}

#[test]
fn a_store_with_more_than_its_shelves_hold_fills_them() {
    let mut rules = Rules::standard();
    rules.market.goods[Good::Rations as usize].store = 40;
    let mut app = ruled_app(rules, Duration::ZERO, SMALLEST, 7);
    leave_table(&mut app);
    run_to_bidding(&mut app);
    app.update();
    assert!(market(&app).store > 12);
    let green = Art::standard().jobs[Good::Rations as usize].colour.into();
    assert_eq!(at_the_store(&app, green), 9 * 12);
}

#[test]
fn the_ship_buys_what_goes_off_world() {
    let mut rules = Rules::standard();
    rules.market.goods[Good::Nepeta as usize].stock = 1;
    let mut app = ruled_app(rules, Duration::ZERO, SMALLEST, 7);
    leave_table(&mut app);
    run_until(&mut app, |phase| matches!(phase, Phase::Auction(_)));
    while !market(&app).is_off_world {
        assert_eq!(at_the_store(&app, hull()), 0);
        app.update();
    }
    app.update();
    assert!(at_the_store(&app, hull()) > 60, "most of the ship");
}
