//! The round on screen: the table, the land rush, whose turn it is, and the
//! two lines of text.

use plurimus::testing::send_focus;

use super::*;
use crate::game::pause::Open;
use crate::game::words::phase;

#[test]
fn the_game_opens_on_its_table() {
    insta::assert_snapshot!(composed_frame(&app()));
}

#[test]
fn a_round_ends_on_the_table_and_space_opens_the_next() {
    let mut app = app();
    play_round(&mut app);
    app.update();
    let frame = composed_frame(&app);
    assert!(frame.contains("SUMMARY"));
    assert!(frame.contains("the most"), "{frame}");
    let standings = view(&app).colony.holdings.map(|it| it.standing);
    let place = |seat: usize| frame.find(&standings[seat].to_string()).unwrap();
    let highest = (0..4).max_by_key(|seat| standings[*seat]).unwrap();
    assert!((0..4).all(|seat| place(highest) <= place(seat)), "{frame}");
    press_key(&mut app, character(' '));
    assert!(!composed_frame(&app).contains("TOTAL"));
    assert!(composed_frame(&app).contains("ROUND 2 OF 9: LAND RUSH"));
}

#[test]
fn a_land_rush_shows_every_cursor_and_the_time_left() {
    let mut app = app();
    leave_table(&mut app);
    let clock = Color::from(Art::standard().hall.clock);
    assert_eq!(pixel(&app, 143, 6), clock);
    reports_releases(&mut app, true);
    write_key(&mut app, Key::ArrowLeft);
    updates(&mut app, 60);
    // Yours stopped at the left edge, round the plot in the port's row.
    assert_eq!(pixel(&app, 0, 40), suit(0));
    assert_eq!(pixel(&app, 1, 32), suit(0));
    assert_ne!(pixel(&app, 2, 40), suit(0), "you see the plot through it");
    assert_ne!(pixel(&app, 143, 6), clock, "some of it is gone");
    assert_eq!(pixel(&app, 143, 79), clock);
    let others = (1..4).filter(|seat| {
        let painted = |x| (0..80).any(|y| pixel(&app, x, y) == suit(*seat));
        (0..144).any(painted)
    });
    assert_eq!(others.count(), 3, "as a cursor or round their plot");
}

/// The plot you point at.
fn pointed(app: &App) -> PlotId {
    match view(app).phase {
        Phase::LandRush(rush) => rush.cursors[0],
        other => panic!("{other:?}"),
    }
}

#[test]
fn without_key_releases_each_press_moves_your_box_one_plot() {
    let mut app = app();
    leave_table(&mut app);
    reports_releases(&mut app, false);
    assert_eq!(pointed(&app), PlotId::at(4, 2));
    write_key(&mut app, Key::ArrowLeft);
    updates(&mut app, 15);
    assert_eq!(pointed(&app), PlotId::at(3, 2));
    write_key(&mut app, Key::ArrowLeft);
    write_key(&mut app, Key::ArrowUp);
    updates(&mut app, 2);
    assert_eq!(pointed(&app), PlotId::at(2, 1), "two keys, a plot each");
    // A held key is a press every frame.
    for _ in 0..7 {
        write_key(&mut app, Key::ArrowRight);
        app.update();
    }
    updates(&mut app, 1);
    assert_eq!(pointed(&app), PlotId::at(5, 1));
}

#[test]
fn boxes_on_one_plot_sit_inside_each_other() {
    let mut app = app();
    leave_table(&mut app);
    // All four are on the port, a plot of 16 pixels from (64, 32).
    let inward = [0, 2, 4, 6].map(|in_by| pixel(&app, 64 + in_by, 39));
    assert_eq!(inward, [0, 1, 2, 3].map(suit));
}

#[test]
fn a_cursor_goes_once_its_trader_has_a_plot() {
    let mut app = app();
    leave_table(&mut app);
    let has_plot = |phase: &Phase| match phase {
        Phase::LandRush(rush) => (1..4).find(|seat| rush.has_plot[*seat]),
        other => panic!("{other:?}"),
    };
    run_until(&mut app, |phase| has_plot(phase).is_some());
    updates(&mut app, 1);
    let seat = has_plot(&view(&app).phase).unwrap();
    let everywhere = (0..144).flat_map(|x| (0..80).map(move |y| (x, y)));
    let painted = everywhere.filter(|(x, y)| pixel(&app, *x, *y) == suit(seat));
    assert_eq!(painted.count(), 4 * 15, "the outline of their plot alone");
}

#[test]
fn the_bottom_line_is_in_the_colour_of_whoever_it_is_about() {
    let mut app = app();
    leave_table(&mut app);
    let turn = |app: &App| view(app).phase.turn().map(|turn| turn.seat);
    let mut last = None;
    while !composed_frame(&app).contains("The Milk Bar pays") {
        last = turn(&app);
        app.update();
        if let Some(SeatId(seat)) = turn(&app).filter(|seat| Some(*seat) == last) {
            assert_eq!(line_colour(&app), suit(seat.into()));
        }
    }
    let SeatId(winner) = last.unwrap();
    assert_ne!(turn(&app), last, "the next one's turn is on");
    assert_eq!(line_colour(&app), suit(winner.into()));
}

#[test]
fn the_bottom_line_helps_to_claim_a_plot() {
    let mut app = app();
    leave_table(&mut app);
    assert!(composed_frame(&app).contains("Move your box to a free plot"));
    write_key(&mut app, Key::ArrowLeft);
    updates(&mut app, 60);
    let land = view(&app).colony.plots[18].terrain;
    let good = match land {
        Some(Terrain::Fertile) => "good for Rations. It is free to claim.",
        Some(Terrain::Flat) => "good for Power. It is free to claim.",
        Some(Terrain::Hills) => "good for Alloy. It is free to claim.",
        _ => "fair for anything. It is free to claim.",
    };
    assert!(composed_frame(&app).contains(good), "{land:?}");
    write_release(&mut app, Key::ArrowLeft);
    press_key(&mut app, character(' '));
    assert!(composed_frame(&app).contains("Your claim is in."));
    let yours = |app: &App| view(app).colony.plots[18].owner == Some(SEAT);
    while !yours(&app) {
        app.update();
    }
    assert!(composed_frame(&app).contains("The plot is yours."));
}

#[test]
fn f_speeds_up_a_bot_s_turn_and_nothing_else() {
    let mut app = app();
    leave_table(&mut app);
    let ticks = |app: &mut App| {
        let before = view(app).tick;
        app.update();
        view(app).tick - before
    };
    press_key(&mut app, character('f'));
    assert_eq!(ticks(&mut app), 1, "not in a land rush");
    run_until(
        &mut app,
        |phase| matches!(phase, Phase::Turn(turn) if turn.seat != SEAT),
    );
    app.update();
    assert!(!composed_frame(&app).contains("f speed"), "no key is named");
    for speed in [2, 4, 1] {
        press_key(&mut app, character('f'));
        assert_eq!(ticks(&mut app), speed);
    }
    press_key(&mut app, character('f'));
    run_until(
        &mut app,
        |phase| matches!(phase, Phase::Turn(turn) if turn.seat == SEAT),
    );
    assert_eq!(ticks(&mut app), 1, "your own is as long as ever");
}

#[test]
fn losing_focus_pauses_until_a_key_which_does_nothing_else() {
    let mut app = app();
    leave_table(&mut app);
    send_focus(&mut app, false);
    let held = view(&app).tick;
    updates(&mut app, 10);
    assert_eq!(view(&app).tick, held);
    assert!(composed_frame(&app).contains("PAUSED"));
    press_key(&mut app, character(' '));
    assert!(!composed_frame(&app).contains("PAUSED"));
    updates(&mut app, 3);
    assert!(view(&app).tick > held);
    // On the port a press that got through would be refused.
    let frame = composed_frame(&app);
    assert!(!frame.contains("That plot is taken."), "{frame}");
}

#[test]
fn every_phase_has_its_name() {
    let mut app = app();
    let name = |app: &App| phase(app.world().resource::<Play>(), Open::Nothing);
    assert_eq!(name(&app), "SUMMARY");
    leave_table(&mut app);
    let mut names = vec![];
    while !matches!(view(&app).phase, Phase::Standings { .. }) {
        if names.last() != Some(&name(&app)) {
            names.push(name(&app));
        }
        play_frame(&mut app);
    }
    // Half of the smallest window, less the longest purse.
    assert!(names.iter().all(|name| name.len() <= 32), "{names:?}");
    let turns = names.iter().filter(|name| name.ends_with("TURN")).count();
    assert_eq!(turns, 4, "{names:?}");
    assert!(names.contains(&"ROUND 1 OF 9: YOUR TURN".into()));
    assert!(names.contains(&"ROUND 1 OF 9: BLUE'S TURN".into()));
    assert_eq!(names[0], "ROUND 1 OF 9: LAND RUSH");
    assert_eq!(names[5], "ROUND 1 OF 9: CROP BLIGHT");
    assert_eq!(names[6], "ROUND 1 OF 9: PRODUCTION");
    let auctions =
        ["RATIONS", "POWER", "ALLOY"].map(|good| format!("ROUND 1 OF 9: {good}, PRICE "));
    assert_eq!(names.len(), 7 + auctions.len());
    for (name, auction) in names[7..].iter().zip(auctions) {
        assert!(name.starts_with(&auction), "{name}");
    }
}

#[test]
fn the_harvest_is_summed_up_and_stays_until_space() {
    for size in [SMALLEST, LARGE] {
        let mut app = sized_app(Duration::ZERO, size);
        leave_table(&mut app);
        let is_on = |phase: &Phase| matches!(phase, Phase::Production(_));
        run_until(&mut app, is_on);
        assert!(!says(&mut app, "Your plots"), "it is still coming up");
        run_until(&mut app, |phase| is_on(phase) && phase.is_pause());
        let stock = view(&app).colony.holding(SEAT).stock;
        for _ in 0..10 {
            assert!(says(&mut app, "You have nobody at work."), "{size:?}");
            updates(&mut app, 50);
        }
        press_key(&mut app, character(' '));
        assert!(matches!(view(&app).phase, Phase::Auction(_)));
        assert_eq!(view(&app).colony.holding(SEAT).stock, stock);
    }
}

#[test]
fn production_shows_a_dot_for_each_unit() {
    let mut app = app();
    leave_table(&mut app);
    run_until(
        &mut app,
        |phase| matches!(phase, Phase::Production(it) if it.shown >= 2),
    );
    let plots = view(&app).colony.plots;
    let made = plots.iter().position(|plot| plot.produced == 2).unwrap() as u16;
    let job = plots[usize::from(made)].job().unwrap();
    let ink = Color::from(Art::standard().jobs[job as usize].colour);
    let (left, top) = (made % 9 * 16, made / 9 * 16);
    let dots = [1, 3, 5].map(|x| pixel(&app, left + x, top + 13) == ink);
    assert_eq!(dots, [true, true, false]);
}
