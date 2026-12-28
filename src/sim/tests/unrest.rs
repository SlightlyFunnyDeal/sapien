//! Unrest: what the humans mind, the mood it makes, who plots, and what they
//! take and break.

use super::*;

/// The number, in hundredths.
const fn unrest(game: &Game) -> i32 {
    game.secrets.unrest
}

/// Plays on until the turns begin.
fn begin(game: &mut Game) -> Vec<Event> {
    until(game, |phase| matches!(phase, Phase::Turn(_)))
}

/// A game whose next tick produces, in this mood, with no Unrest and enough of
/// everything but Alloy.
fn before(mood: Mood) -> Game {
    let mut game = super::before(0);
    game.colony.mood = mood;
    game
}

/// A turn of yours on a plot with a human on Alloy, whoever owns it.
fn on_plot(owner: SeatId) -> (Game, PlotId) {
    let mut game = rushing(0);
    begin(&mut game);
    let plot = own(&mut game, owner, Terrain::Hills, Some(Good::Alloy));
    your_turn_at(&mut game, Place::Map(plot.middle()));
    (game, plot)
}

pub(super) fn ask(game: &mut Game, input: Input) -> Vec<Event> {
    game.step(&[(YOU, input)])
}

const fn inspect(was_plotting: bool) -> Deed {
    Deed::Inspect { was_plotting }
}

#[test]
fn a_mood_starts_at_each_line_and_is_settled_as_the_turns_begin() {
    for (unrest, mood) in [
        (0, Mood::Calm),
        (2499, Mood::Calm),
        (2500, Mood::Uneasy),
        (4999, Mood::Uneasy),
        (5000, Mood::Angry),
        (7499, Mood::Angry),
        (7500, Mood::Furious),
    ] {
        for from in [Mood::Calm, Mood::Furious] {
            let mut game = rushing(unrest);
            game.colony.mood = from;
            let changes = begin(&mut game)
                .into_iter()
                .filter(|event| matches!(event, Event::MoodChanged { .. }));
            let expected = (mood != from).then_some(Event::MoodChanged { from, to: mood });
            assert_eq!(changes.collect::<Vec<_>>(), Vec::from_iter(expected));
            game.secrets.unrest = 9000;
            idle(&mut game, 100);
            assert_eq!(game.view(YOU).colony.mood, mood, "it stays for the round");
        }
    }
}

#[test]
fn the_mood_is_settled_after_a_sale_and_when_no_plot_is_free_too() {
    let mut game = rushing(2500);
    game.rules.market.sale.one_in = 1;
    game.rules.market.sale.first_round = 1;
    until(&mut game, |phase| matches!(phase, Phase::Auction(_)));
    assert_eq!(game.colony.mood, Mood::Calm);
    begin(&mut game);
    assert_eq!(game.colony.mood, Mood::Uneasy);

    let mut full = self::game();
    full.secrets.unrest = 2500;
    for plot in &mut full.colony.plots {
        plot.owner = plot.terrain.map(|_| RIVAL);
    }
    leave_table(&mut full);
    assert!(matches!(full.phase, Phase::Turn(_)));
    assert_eq!(full.colony.mood, Mood::Uneasy);
}

#[test]
fn no_view_gives_unrest_or_the_humans_score_away() {
    let views = [2500, 4999].map(|unrest| {
        let mut game = rushing(0);
        begin(&mut game);
        game.secrets.unrest = unrest;
        game.secrets.loot.escaped = unrest as u16;
        // Nor what is still to come.
        game.secrets.deck.truncate(unrest as usize / 1000);
        game.secrets.incidents.good.truncate(unrest as usize / 1000);
        SeatId::ALL.map(|seat| format!("{:?}", game.view(seat)))
    });
    assert_eq!(views[0], views[1]);
}

#[test]
fn each_thing_the_humans_mind_adds_what_the_rules_say() {
    // Humans at work, Rations and Power in stock, and what it comes to.
    for (humans, rations, power, expected) in [
        (0, 50, 50, 0),
        (4, 50, 50, 4 * 50),
        (4, 0, 50, 4 * 50 + 4 * 300),
        (4, 3, 50, 4 * 50 + 2 * 300),
        (4, 50, 1, 4 * 50 + 3 * 200),
        // The unfed don't ask for Power.
        (4, 3, 1, 4 * 50 + 2 * 300 + 200),
    ] {
        let mut game = before(Mood::Calm);
        for _ in 0..humans {
            own(&mut game, YOU, Terrain::Hills, Some(Good::Alloy));
        }
        let stock = &mut game.colony.holding_mut(YOU).stock;
        (stock[0], stock[1]) = (rations, power);
        idle(&mut game, 1);
        assert_eq!(unrest(&game), expected, "{humans} {rations} {power}");
    }
}

/// How many of 40 humans plot once the turns have begun with this much Unrest,
/// of whom the first `already` did before.
fn plotters(unrest: i32, already: usize) -> usize {
    let mut game = rushing(unrest);
    game.rules.uprising.per_point = 0;
    for (index, plot) in game.colony.plots.iter_mut().enumerate().take(41) {
        if plot.terrain.is_some() {
            let is_plotting = index < already;
            let human = Worker {
                plotting: if is_plotting {
                    Plotting::Yes
                } else {
                    Plotting::No
                },
                ..Worker::new(Good::Power)
            };
            (plot.owner, plot.human) = (Some(RIVAL), Some(human));
        }
    }
    begin(&mut game);
    let plots = game.colony.plots.iter();
    plots.filter(|plot| plot.is_plotting()).count()
}

#[test]
fn humans_plot_when_it_is_not_calm_and_the_more_the_worse_it_is() {
    assert_eq!(plotters(2499, 0), 0);
    assert_eq!(plotters(2499, 10), 0, "a calm round ends it");
    let counts = [2500, 5000, 20_000].map(|unrest| plotters(unrest, 0));
    assert!(counts[0] < counts[1] && counts[1] < counts[2], "{counts:?}");
    assert!((1..=10).contains(&counts[0]), "{counts:?}");
    assert!(plotters(2500, 10) >= 10, "who plots goes on");
}

#[test]
fn an_overworked_plot_makes_two_more_once_and_costs_unrest_at_once() {
    let (mut game, plot) = on_plot(YOU);
    assert_eq!(
        ask(&mut game, Input::Overwork),
        [did_on(plot, Deed::Overwork)]
    );
    assert_eq!(unrest(&game), 300);
    assert_eq!(
        ask(&mut game, Input::Overwork),
        [refused(Refusal::Done)],
        "once a round"
    );
    assert_eq!(unrest(&game), 300);
    assert!(game.view(RIVAL).colony.plot(plot).is_overworked());
    game.rules.production.luck = [0; 5];
    game.colony.holding_mut(YOU).stock = [50, 50, 0, 0];
    until(&mut game, |phase| matches!(phase, Phase::Auction(_)));
    assert_eq!(game.colony.plot(plot).produced, 6);
    assert_eq!(game.colony.holding(YOU).stock[2], 6);
}

#[test]
fn nobody_works_late_in_the_last_round() {
    for rounds in [
        Rules::standard().rounds,
        Rules::standard().modes.quick.rounds,
    ] {
        let (mut game, plot) = on_plot(YOU);
        game.rules.rounds = rounds;
        game.colony.round = rounds;
        let last = [refused(Refusal::LastRound)];
        assert_eq!(ask(&mut game, Input::Overwork), last);
        assert!(!game.colony.plot(plot).is_overworked());
        assert_eq!(unrest(&game), 0);
        // Whatever else stands in the way is said first.
        let plain = *game.colony.plot(plot);
        let human = Worker::new(Good::Alloy);
        let buried = Worker {
            is_buried: true,
            ..human
        };
        let late = Worker {
            is_overworked: true,
            ..human
        };
        for (owner, human, refusal) in [
            (RIVAL, Some(human), Refusal::NotYours),
            (YOU, None, Refusal::NobodyHere),
            (YOU, Some(buried), Refusal::Buried),
            (YOU, Some(late), Refusal::Done),
        ] {
            let other = game.colony.plot_mut(plot);
            (other.owner, other.human) = (Some(owner), human);
            assert_eq!(ask(&mut game, Input::Overwork), [refused(refusal)]);
        }
        *game.colony.plot_mut(plot) = plain;
        game.colony.round = rounds - 1;
        let late = [did_on(plot, Deed::Overwork)];
        assert_eq!(ask(&mut game, Input::Overwork), late);
    }
}

#[test]
fn inspecting_stops_a_plotter_and_calms_things_and_does_nothing_to_another() {
    for owner in [YOU, RIVAL] {
        let (mut game, plot) = on_plot(owner);
        game.secrets.unrest = 1000;
        assert_eq!(
            ask(&mut game, Input::Inspect),
            [did_on(plot, inspect(false))]
        );
        assert_eq!(unrest(&game), 1000);
        worker(&mut game, plot).plotting = Plotting::Yes;
        assert!(game.view(SeatId(3)).colony.plot(plot).is_plotting());
        assert_eq!(
            ask(&mut game, Input::Inspect),
            [did_on(plot, inspect(true))]
        );
        assert_eq!(unrest(&game), 600);
        assert!(!game.colony.plot(plot).is_plotting());
        worker(&mut game, plot).plotting = Plotting::Yes;
        game.secrets.unrest = 100;
        ask(&mut game, Input::Inspect);
        assert_eq!(unrest(&game), 0, "never below nothing");
    }
}

#[test]
fn keys_are_refused_where_there_is_nobody_and_overwork_on_another_s_plot() {
    let (mut game, plot) = on_plot(RIVAL);
    let not_yours = [refused(Refusal::NotYours)];
    assert_eq!(ask(&mut game, Input::Overwork), not_yours);
    game.colony.plot_mut(plot).human = None;
    for owner in [YOU, RIVAL] {
        game.colony.plot_mut(plot).owner = Some(owner);
        for key in [Input::Overwork, Input::Inspect, Input::Incite] {
            assert_eq!(ask(&mut game, key), [refused(Refusal::NobodyHere)]);
        }
    }
    the_turn(&mut game).place = Place::Port(CORRIDOR.middle());
    for key in [Input::Overwork, Input::Inspect, Input::Incite] {
        assert_eq!(ask(&mut game, key), [refused(Refusal::Nothing)]);
    }
    assert_eq!(unrest(&game), 0);
}

#[test]
fn an_incited_human_plots_at_once_and_until_someone_inspects_them() {
    let (mut game, plot) = on_plot(RIVAL);
    assert_eq!(ask(&mut game, Input::Incite), [did_on(plot, Deed::Incite)]);
    assert_eq!(unrest(&game), 500);
    let there = game.view(SeatId(3)).colony;
    assert!(there.plot(plot).is_plotting() && there.plot(plot).is_incited());
    // Past a round that begins calm, which ends it for the others.
    let other = own(&mut game, RIVAL, Terrain::Hills, Some(Good::Alloy));
    worker(&mut game, other).plotting = Plotting::Yes;
    until(&mut game, |phase| matches!(phase, Phase::Standings { .. }));
    game.secrets.unrest = 0;
    game.step(&[(YOU, Input::Act)]);
    begin(&mut game);
    assert_eq!(game.colony.mood, Mood::Calm);
    let plots = |game: &Game, at| game.colony.plot(at).is_plotting();
    assert_eq!((plots(&game, plot), plots(&game, other)), (true, false));
    your_turn_at(&mut game, Place::Map(plot.middle()));
    assert_eq!(
        ask(&mut game, Input::Inspect),
        [did_on(plot, inspect(true))]
    );
    let there = game.colony.plot(plot);
    assert_eq!((there.is_plotting(), there.is_incited()), (false, false));
}

#[test]
fn a_trader_incites_once_a_turn_and_only_a_rival_s() {
    let (mut game, plot) = on_plot(YOU);
    assert_eq!(ask(&mut game, Input::Incite), [refused(Refusal::Yours)]);
    game.colony.plot_mut(plot).owner = Some(RIVAL);
    worker(&mut game, plot).plotting = Plotting::Incited;
    let done = [refused(Refusal::Done)];
    assert_eq!(ask(&mut game, Input::Incite), done, "someone did before");
    worker(&mut game, plot).plotting = Plotting::No;
    assert_eq!(ask(&mut game, Input::Incite), [did_on(plot, Deed::Incite)]);
    worker(&mut game, plot).plotting = Plotting::No;
    assert_eq!(ask(&mut game, Input::Incite), done);
    assert_eq!(unrest(&game), 500);
}

#[test]
fn the_informant_tells_whoever_pays_and_nobody_else_and_only_for_the_round() {
    for (unrest, odds) in [
        (0, Odds::None),
        (2500, Odds::None),
        (2600, Odds::Slim),
        (4585, Odds::Slim),
        (4600, Odds::Fair),
        (6670, Odds::Fair),
        (6700, Odds::High),
        (10_800, Odds::High),
        (10_850, Odds::Certain),
    ] {
        let (mut game, _) = on_plot(RIVAL);
        the_turn(&mut game).place = Place::Port(Room::Informant.floor().middle());
        game.secrets.unrest = unrest;
        // Nobody knows what the deck has next.
        game.secrets.deck.push(ColonyEvent::Jailbreak);
        let credits = game.colony.holding(YOU).credits;
        assert_eq!(ask(&mut game, Input::Act), [did(Deed::Ask)]);
        assert_eq!(game.colony.holding(YOU).credits, credits - 40);
        assert_eq!(game.view(YOU).tip, Some(odds), "{unrest}");
        assert_eq!(game.view(RIVAL).tip, None);
        assert_eq!(game.view(SeatId(200)).tip, None);
        assert_eq!(ask(&mut game, Input::Act), [refused(Refusal::Done)]);
        until(&mut game, |phase| matches!(phase, Phase::Standings { .. }));
        assert_eq!(game.view(YOU).tip, Some(odds));
        game.step(&[(YOU, Input::Act)]);
        assert_eq!(game.view(YOU).tip, None, "a round later it is old");
    }
}

#[test]
fn whoever_takes_a_plot_over_neither_plots_nor_works_late() {
    let new = Hands::human(Some(Good::Power), 0);
    for hands in [Hands::Empty, new] {
        let (mut game, plot) = on_plot(YOU);
        the_turn(&mut game).hands = hands;
        let there = worker(&mut game, plot);
        (there.plotting, there.is_overworked) = (Plotting::Incited, true);
        ask(&mut game, Input::Act);
        let there = game.colony.plot(plot);
        assert_eq!((there.is_plotting(), there.is_overworked()), (false, false));
        assert!(!there.is_incited());
    }
}

/// How often 200 rounds in this mood came to something, and what the last of
/// them came to.
fn mischief(mood: Mood, set: impl Fn(&mut Game), is_it: impl Fn(&Event) -> bool) -> (usize, Game) {
    let mut last = before(mood);
    let mut count = 0;
    for seed in 0..200 {
        let mut game = before(mood);
        game.chance.unrest = Dice::new(seed, 9);
        set(&mut game);
        count += idle(&mut game, 1)
            .into_iter()
            .filter(|event| is_it(event))
            .count();
        last = game;
    }
    (count, last)
}

#[test]
fn alloy_goes_missing_half_the_time_and_never_the_last_one() {
    let stolen = Event::Stolen {
        seat: YOU,
        good: Good::Alloy,
        units: 1,
    };
    let thefts = |mood, alloy: i32| {
        let set = |game: &mut Game| game.colony.holding_mut(YOU).stock[2] = alloy;
        let (count, game) = mischief(mood, set, |event| *event == stolen);
        assert!([alloy, alloy - 1].contains(&game.colony.holding(YOU).stock[2]));
        count
    };
    assert_eq!(thefts(Mood::Calm, 9), 0);
    for mood in [Mood::Uneasy, Mood::Angry, Mood::Furious] {
        assert!((70..130).contains(&thefts(mood, 2)), "{mood:?}");
        assert_eq!(thefts(mood, 1), 0);
    }
}

#[test]
fn a_plotter_that_would_have_worked_is_sabotaged_every_other_round() {
    let sabotages = |mood, rations: i32, plots: bool| {
        let set = |game: &mut Game| {
            // A crew of three, of which one plots.
            let crew = [(); 3].map(|()| own(game, YOU, Terrain::Hills, Some(Good::Alloy)));
            worker(game, crew[1]).plotting = if plots { Plotting::Yes } else { Plotting::No };
            game.colony.holding_mut(YOU).stock[0] = rations;
        };
        let is_it = |event: &Event| matches!(event, Event::Sabotaged { seat: YOU, .. });
        let (count, game) = mischief(mood, set, is_it);
        (count, game.secrets.harvest)
    };
    for mood in [Mood::Angry, Mood::Furious] {
        let (count, _) = sabotages(mood, 50, true);
        assert!((70..130).contains(&count), "{mood:?}: {count}");
        assert_eq!(sabotages(mood, 50, false).0, 0, "nobody plots");
        assert_eq!(sabotages(mood, 0, true).0, 0, "nobody works");
    }
    assert_eq!(sabotages(Mood::Uneasy, 50, true).0, 0);
}

#[test]
fn a_sabotaged_plot_makes_nothing_and_is_no_part_of_a_crew() {
    let mut game = before(Mood::Angry);
    game.rules.unrest.sabotage = 1000;
    let crew = [(); 3].map(|()| own(&mut game, YOU, Terrain::Hills, Some(Good::Alloy)));
    worker(&mut game, crew[1]).plotting = Plotting::Yes;
    let events = idle(&mut game, 1);
    let sabotaged = Event::Sabotaged {
        seat: YOU,
        plot: crew[1],
    };
    assert!(events.contains(&sabotaged), "{events:?}");
    let made = crew.map(|plot| game.secrets.harvest[usize::from(plot.0)]);
    assert_eq!(made, [4, 0, 4]);
    let stock = game.colony.holding(YOU).stock;
    assert_eq!((stock[0], stock[1]), (46, 47), "it had its upkeep");
}
