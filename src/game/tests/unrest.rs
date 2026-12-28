//! Unrest on screen: the whispers, the line for a new mood, and the keys that
//! overwork and inspect.

use super::*;

/// Rules by which the humans are in the first mood but calm from the start, and
/// all of them plot from the second round on. No bot stops them.
fn restless() -> Rules {
    let mut rules = Rules::standard();
    rules.unrest.moods = [0, i32::MAX - 1, i32::MAX];
    rules.unrest.plotting = 10_000;
    let bots = &mut rules.bots;
    for bot in [&mut bots.steward, &mut bots.monopolist, &mut bots.agitator] {
        bot.calms = Calms::Nobody;
    }
    rules
}

/// The colour of the bubble on `plot`, or of what is there without one.
fn bubble(app: &App, plot: PlotId) -> Color {
    // In its top row, over the dots.
    pixel_on(app, plot, (12, 6))
}

/// Your second turn, outside, with plotters about.
fn among_plotters(size: TerminalSize) -> App {
    among_plotters_by(restless(), size)
}

fn among_plotters_by(rules: Rules, size: TerminalSize) -> App {
    let mut app = ruled_app(rules, Duration::ZERO, size, 7);
    play_round(&mut app);
    until_your_turn(&mut app);
    walk_out(&mut app, Key::ArrowLeft);
    app
}

#[test]
fn a_plotter_whispers_one_second_in_four_and_nobody_else_does() {
    for size in [SMALLEST, LARGE] {
        let mut app = among_plotters(size);
        let white = Art::standard().whisper.moods[0].into();
        let mut heard = [0; crate::sim::PLOTS];
        let mut most_at_once = 0;
        for _ in 0..80 {
            app.update();
            for (count, plot) in heard.iter_mut().zip(PlotId::all()) {
                *count += u32::from(bubble(&app, plot) == white);
            }
            let at_once = PlotId::all().filter(|plot| bubble(&app, *plot) == white);
            most_at_once = most_at_once.max(at_once.count());
        }
        let plots = view(&app).colony.plots;
        let plotters = plots.iter().filter(|plot| plot.is_plotting()).count();
        assert!(most_at_once < plotters, "each in its own time");
        assert!(
            plots
                .iter()
                .any(|plot| !plot.is_plotting() && plot.owner.is_some())
        );
        for (plot, count) in plots.iter().zip(heard) {
            let ticks = if plot.is_plotting() { 20 } else { 0 };
            assert_eq!(count, ticks, "{plot:?}");
        }
    }
}

fn is_yours(app: &App) -> bool {
    matches!(view(app).phase, Phase::Turn(turn) if turn.seat == SEAT)
}

#[test]
fn a_whisper_that_does_not_carry_shows_as_long_as_the_cat_is_near() {
    for size in [SMALLEST, LARGE] {
        let mut rules = restless();
        rules.unrest.earshot = Some(1);
        let mut app = among_plotters_by(rules, size);
        let white = Art::standard().whisper.moods[0].into();
        let mut seen = 0;
        while is_yours(&app) {
            for (id, plot) in PlotId::all().zip(&view(&app).colony.plots) {
                assert_eq!(bubble(&app, id) == white, plot.is_plotting(), "{id:?}");
                seen += u32::from(plot.is_plotting());
            }
            app.update();
        }
        assert!(seen > 0, "somebody plots next to the base");
        app.update();
        assert!(!view(&app).colony.plots.iter().any(Plot::is_plotting));
    }
}

#[test]
fn the_bubble_takes_the_mood_s_colour() {
    let colours = Art::standard().whisper.moods;
    for (moods, colour) in [([-1, 0, i32::MAX], colours[1]), ([-2, -1, 0], colours[2])] {
        for size in [SMALLEST, LARGE] {
            let mut rules = restless();
            rules.unrest.moods = moods;
            let mut app = among_plotters_by(rules, size);
            let is_drawn = (0..80).any(|_| {
                app.update();
                PlotId::all().any(|plot| bubble(&app, plot) == colour.into())
            });
            assert!(is_drawn, "{colour:?} at {size:?}");
        }
    }
}

#[test]
fn a_theft_is_told_first_and_takes_turns_with_what_else_went_wrong() {
    let mut rules = restless();
    rules.unrest.theft = 1000;
    let goods = &mut rules.market.goods;
    (goods[0].stock, goods[2].stock) = (0, 5);
    let mut app = ruled_app(rules, Duration::ZERO, SMALLEST, 7);
    leave_table(&mut app);
    run_until(&mut app, |phase| matches!(phase, Phase::Production(_)));
    // No plot makes anything, so there is nothing to watch first.
    let lines = [
        "1 Alloy has gone missing.",
        "short. The unfed",
        "You have nobody at work.",
    ];
    for at in [0, 1, 2, 0, 1, 2] {
        updates(&mut app, 3);
        for (other, line) in lines.into_iter().enumerate() {
            assert_eq!(says(&mut app, line), other == at, "{line} at {at}");
        }
        updates(&mut app, 57);
    }
    press_key(&mut app, character(' '));
    assert!(matches!(view(&app).phase, Phase::Auction(_)));
    assert!(!lines.into_iter().any(|line| says(&mut app, line)));
}

#[test]
fn whispers_stop_when_the_turns_are_over() {
    let mut app = among_plotters(SMALLEST);
    run_until(&mut app, |phase| matches!(phase, Phase::Production(_)));
    assert!(view(&app).colony.plots.iter().any(Plot::is_plotting));
    let white = Art::standard().whisper.moods[0].into();
    while !view(&app).phase.is_pause() {
        assert!(PlotId::all().all(|plot| bubble(&app, plot) != white));
        app.update();
    }
}

/// An app as the first turns begin, in a round that sold a plot.
fn after_a_sale(seed: u64) -> App {
    let mut rules = restless();
    (rules.market.sale.one_in, rules.market.sale.first_round) = (1, 1);
    let mut app = ruled_app(rules, Duration::ZERO, SMALLEST, seed);
    leave_table(&mut app);
    run_until(&mut app, |phase| matches!(phase, Phase::Auction(_)));
    run_until(&mut app, |phase| matches!(phase, Phase::Turn(_)));
    app
}

/// Whether the line says what became of the plot for sale.
fn is_sale(app: &App) -> bool {
    let frame = composed_frame(app);
    let lines = [
        "for the plot.",
        "Nobody wanted the plot.",
        "The plot is yours",
    ];
    lines.into_iter().any(|line| frame.contains(line))
}

#[test]
fn what_happens_in_one_tick_is_told_one_thing_after_the_other() {
    let mut app = after_a_sale(7);
    let whispers = "The calm is wearing off, and the humans whisper.";
    assert!(is_sale(&app) && !composed_frame(&app).contains(whispers));
    updates(&mut app, 62);
    assert!(!is_sale(&app) && composed_frame(&app).contains(whispers));
    updates(&mut app, 102);
    assert!(!composed_frame(&app).contains(whispers));
}

#[test]
fn a_sale_and_a_new_mood_are_still_told_when_you_walk_on() {
    let mut app = (0..20)
        .map(after_a_sale)
        .find(is_yours)
        .expect("you go first in one of them");
    write_key(&mut app, Key::ArrowLeft);
    updates(&mut app, 3);
    assert!(is_sale(&app));
    updates(&mut app, 60);
    assert!(composed_frame(&app).contains("The calm is wearing off, and the humans whisper."));
}

#[test]
fn o_overworks_i_inspects_and_x_incites_and_all_stop_the_cat_without_releases() {
    let keys = [
        ('o', Input::Overwork),
        ('i', Input::Inspect),
        ('x', Input::Incite),
    ];
    for (key, input) in keys {
        for does in [true, false] {
            let mut app = app();
            reports_releases(&mut app, does);
            write_key(&mut app, Key::ArrowRight);
            app.update();
            write_key(&mut app, character(key));
            app.update();
            let sent = app.world().resource::<Play>().said();
            assert_eq!(sent.contains(&Input::Walk(None)), !does, "{key} {does}");
            assert_eq!(sent.iter().filter(|it| **it == input).count(), 1);
        }
    }
}

#[test]
fn asking_where_nobody_works_is_answered() {
    let mut app = app();
    until_your_turn(&mut app);
    walk_out(&mut app, Key::ArrowLeft);
    press_key(&mut app, character('i'));
    app.update();
    assert!(says(&mut app, "There is no human here to ask."));
}
