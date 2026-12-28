//! What land and a human on it are worth to a bot.

use super::*;
use crate::sim::{Clock, Hands, Mood, Place, Plotting, Room, Turn};

/// A colony where everything costs 30 and the bot owns nothing.
pub(super) fn colony() -> Colony {
    let mut colony = game(7).view(BOT).colony;
    (colony.prices, colony.round) = ([30; 4], 1);
    colony
}

/// Plots of this terrain.
pub(super) fn plots(colony: &Colony, terrain: Terrain) -> Vec<PlotId> {
    let is_it = |plot: &PlotId| colony.plot(*plot).terrain == Some(terrain);
    PlotId::all().filter(is_it).collect()
}

/// Gives the bot a plot, with a human on this job if there is one.
pub(super) fn give(colony: &mut Colony, plot: PlotId, job: Option<Good>) {
    let plot = &mut colony.plots[usize::from(plot.0)];
    (plot.owner, plot.human) = (Some(BOT), job.map(Worker::new));
}

#[test]
fn a_bot_takes_another_plot_when_the_one_it_wants_is_gone() {
    let mut game = game(7);
    while !matches!(game.view(BOT).phase, Phase::LandRush(_)) {
        game.step(&[]);
    }
    let mut bot = Bot::new(Temper::Steward, BOT, &Rules::standard(), 7);
    let mut view = game.view(BOT);
    let target = |bot: &Bot| bot.race.and_then(|race| race.target);
    bot.input(&view);
    assert_eq!(target(&bot), None, "it takes a moment");
    view.tick += u64::from(Rules::standard().bots.react_ticks);
    bot.input(&view);
    let first = target(&bot).unwrap();
    bot.input(&view);
    assert_eq!(target(&bot), Some(first), "it knows what it wants");
    view.colony.plots[usize::from(first.0)].owner = Some(SeatId(0));
    bot.input(&view);
    assert!(target(&bot).is_some_and(|second| second != first));
}

#[test]
fn a_plot_is_worth_more_for_what_a_bot_runs_short_of() {
    let rules = Rules::standard();
    let mut colony = colony();
    let mixed = plots(&colony, Terrain::Mixed);
    let best = |colony: &Colony, temper: Temper| {
        let eye = temper.eye(BOT, colony, &rules);
        eye.best_job(mixed[0], &eye.values()).0
    };
    // Only a cat to feed, and nothing that uses Power.
    assert_eq!(best(&colony, Temper::Steward), Good::Rations);
    give(&mut colony, mixed[1], Some(Good::Rations));
    worker(&mut colony, mixed[1]).upgrades = 3;
    // One plot feeds both of them, and now it needs Power.
    assert_eq!(best(&colony, Temper::Steward), Good::Power);
    // A survey settles what a plot's Nepeta is.
    colony.plots[usize::from(mixed[0].0)].richness = Some(4);
    colony.prices[Good::Nepeta as usize] = 140;
    assert_eq!(best(&colony, Temper::Steward), Good::Nepeta);
}

#[test]
fn a_glut_lowers_what_a_good_is_worth() {
    let rules = Rules::standard();
    let mut colony = colony();
    let alloy = |colony: &Colony| {
        Temper::Steward.eye(BOT, colony, &rules).values().goods[Good::Alloy as usize]
    };
    let before = alloy(&colony);
    for hill in &plots(&colony, Terrain::Hills)[..8] {
        give(&mut colony, *hill, Some(Good::Alloy));
        colony.plots[usize::from(hill.0)].owner = Some(SeatId(0));
    }
    assert!(alloy(&colony) < before, "everyone digs for it already");
}

#[test]
fn only_a_human_far_from_its_best_job_is_sent_to_another() {
    let rules = Rules::standard();
    let mut colony = colony();
    let (hill, field) = (
        plots(&colony, Terrain::Hills)[0],
        plots(&colony, Terrain::Fertile)[0],
    );
    let misplaced = |colony: &Colony| Temper::Steward.eye(BOT, colony, &rules).misplaced();
    give(&mut colony, field, Some(Good::Rations));
    give(&mut colony, hill, Some(Good::Alloy));
    assert_eq!(misplaced(&colony), None);
    give(&mut colony, hill, Some(Good::Nepeta));
    assert_eq!(
        misplaced(&colony),
        Some(hill),
        "unsurveyed, it digs on hope"
    );
    colony.plots[usize::from(hill.0)].richness = Some(4);
    colony.prices[Good::Nepeta as usize] = 100;
    assert_eq!(misplaced(&colony), None, "and it was right");
}

#[test]
fn a_bot_surveys_where_nepeta_could_beat_the_best_job() {
    let mut rules = Rules::standard();
    let mut colony = colony();
    let (mixed, flat) = (
        plots(&colony, Terrain::Mixed)[0],
        plots(&colony, Terrain::Flat)[0],
    );
    give(&mut colony, mixed, None);
    give(&mut colony, flat, None);
    colony.prices = [30, 30, 30, 140];
    let wanted = |colony: &Colony, rules: &Rules| {
        let eye = Temper::Steward.eye(BOT, colony, rules);
        let values = eye.values();
        let best = [mixed, flat].map(|plot| eye.best_job(plot, &values).1);
        (
            eye.unsurveyed(),
            if best[0] <= best[1] { mixed } else { flat },
        )
    };
    let (first, poorest) = wanted(&colony, &rules);
    assert_eq!(first, Some(poorest), "it has the least to lose there");
    rules.has_nepeta = false;
    assert_eq!(wanted(&colony, &rules).0, None, "nothing to find");
    rules.has_nepeta = true;
    colony.plots[usize::from(poorest.0)].richness = Some(0);
    let second = wanted(&colony, &rules).0;
    assert!(second.is_some() && second != first, "it knows that one");
    colony.prices[Good::Nepeta as usize] = 30;
    assert_eq!(wanted(&colony, &rules).0, None, "too cheap to look for");
}

#[test]
fn a_bot_pays_for_nothing_that_the_rounds_left_cannot_earn() {
    let rules = Rules::standard();
    let mut colony = colony();
    let field = plots(&colony, Terrain::Fertile)[0];
    give(&mut colony, field, None);
    colony.prices = [20; 4];
    let at = |colony: &Colony, round: u32| {
        let mut colony = colony.clone();
        colony.round = round;
        let eye = Temper::Steward.eye(BOT, &colony, &rules);
        (eye.pays_back(), eye.price(field, 100))
    };
    let (early, late) = (at(&colony, 2), at(&colony, rules.rounds));
    assert_eq!((early.0, late.0), (true, false));
    assert!(late.1 < early.1, "{} and {}", late.1, early.1);
}

#[test]
fn a_bot_upgrades_who_earns_the_most_while_that_pays() {
    let rules = Rules::standard();
    let mut colony = colony();
    let (field, flat) = (
        plots(&colony, Terrain::Fertile)[0],
        plots(&colony, Terrain::Flat)[0],
    );
    give(&mut colony, field, Some(Good::Rations));
    give(&mut colony, flat, Some(Good::Nepeta));
    colony.prices = [60, 30, 20, 80];
    let next = |colony: &Colony, harvests, alloy| {
        let eye = Temper::Steward.eye(BOT, colony, &rules);
        eye.next_patient(harvests, alloy)
    };
    assert_eq!(next(&colony, 8, 3), Some(flat));
    assert_eq!(next(&colony, 8, 2), None, "it has too little for either");
    worker(&mut colony, flat).upgrades = 1;
    assert_eq!(next(&colony, 8, 5), Some(flat), "again, as it earns more");
    assert_eq!(next(&colony, 8, 4), Some(field), "who takes less");
    worker(&mut colony, flat).upgrades = 3;
    assert_eq!(next(&colony, 8, 99), Some(field), "three times each");
    // In a glut a first visit pays for itself in one harvest, by what it counts for.
    let ahead = |colony: &Colony| Temper::Steward.eye(BOT, colony, &rules).ahead(Good::Alloy);
    colony.round = rules.rounds - 1;
    colony.store[Good::Alloy as usize] = 500;
    assert_eq!((next(&colony, 1, 3), ahead(&colony)), (Some(field), 0));
    colony.prices[Good::Alloy as usize] = 160;
    assert_eq!(next(&colony, 1, 3), None, "the Alloy would sell for more");
    assert_eq!(ahead(&colony), -3, "so it buys none");
}

#[test]
fn a_bot_wants_soup_for_all_its_humans_while_it_is_cheap_and_else_for_who_plots() {
    let mut colony = colony();
    let flat = plots(&colony, Terrain::Flat);
    for plot in &flat[..4] {
        give(&mut colony, *plot, Some(Good::Power));
    }
    worker(&mut colony, flat[1]).plotting = Plotting::Yes;
    worker(&mut colony, flat[2]).plotting = Plotting::Incited;
    // Two more work late, for which there is no soup.
    for (plot, plotting) in [(flat[4], Plotting::No), (flat[5], Plotting::Yes)] {
        give(&mut colony, plot, Some(Good::Power));
        let human = worker(&mut colony, plot);
        (human.is_overworked, human.plotting) = (true, plotting);
    }
    // Nepeta costs 30.
    for (most, wanted) in [(None, 0), (Some(29), 2), (Some(30), 4)] {
        let mut rules = Rules::standard();
        rules.bots.soup = most;
        for (mood, need) in [(Mood::Calm, 0), (Mood::Uneasy, 4)] {
            colony.mood = mood;
            let ahead = Temper::Steward
                .eye(BOT, &colony, &rules)
                .ahead(Good::Nepeta);
            assert_eq!(need + ahead, wanted.min(need), "{most:?} {mood:?}");
        }
    }
}

#[test]
fn a_bot_sells_its_last_nepeta_only_if_it_wants_no_soup() {
    let mut view = auction(Side::Sell, 1);
    view.colony = colony();
    view.colony.mood = Mood::Uneasy;
    let flat = plots(&view.colony, Terrain::Flat);
    for plot in &flat[..2] {
        give(&mut view.colony, *plot, Some(Good::Power));
    }
    let market = market(&mut view);
    market.lot = Lot::Good(Good::Nepeta);
    market.traders[usize::from(BOT.0)].need = 2;
    for (most, choice) in [(None, Choice::Sell), (Some(30), Choice::Rest)] {
        let mut rules = Rules::standard();
        rules.bots.soup = most;
        let mut bot = Bot::new(Temper::Steward, BOT, &rules, 7);
        bot.input(&view);
        assert_eq!(bot.seen.unwrap().0, choice, "{most:?}");
    }
}

#[test]
fn a_bot_stays_at_the_vet_while_the_next_visit_pays() {
    let rules = Rules::standard();
    let mut colony = colony();
    let flat = plots(&colony, Terrain::Flat)[0];
    give(&mut colony, flat, None);
    let mut turn = a_turn();
    turn.place = Place::Port(Room::Vet.floor().middle());
    let mut stays = |upgrades, alloy| {
        let job = Some(Good::Power);
        turn.hands = Hands::human(job, upgrades);
        colony.holdings[usize::from(BOT.0)].stock[Good::Alloy as usize] = alloy;
        errand::input(&turn, &Temper::Steward.eye(BOT, &colony, &rules)) == Input::Act
    };
    assert!(stays(0, 3) && stays(1, 5) && stays(2, 7));
    assert!(!stays(1, 4), "it can't pay for the second");
    assert!(!stays(3, 99), "there is no fourth");
}

#[test]
fn bots_survey_move_and_upgrade_humans_and_stop_buying_at_the_end() {
    let games = bot_games(0..12);
    let by = |seats: &[SeatId], wanted: Deed| {
        let events = games.iter().flat_map(|(events, _)| events);
        let is_it = |it: &&Event| matches!(it, Event::Did { seat, deed, .. } if *deed == wanted && seats.contains(seat));
        events.filter(is_it).count()
    };
    let did = |wanted: Deed| by(&SeatId::ALL, wanted);
    let (surveys, moved) = (did(Deed::Survey), did(Deed::PickUp));
    assert!(
        surveys > games.len() && moved > games.len(),
        "{surveys}, {moved}"
    );
    let equipped: usize = Good::ALL.map(|job| did(Deed::Equip(job))).iter().sum();
    let bought = did(Deed::Buy);
    let upgrades = did(Deed::Upgrade);
    assert!(equipped > bought, "some have a new job");
    assert!(
        equipped + upgrades >= bought + moved,
        "each one moved has a new job or an upgrade"
    );
    for seat in SeatId::ALL {
        let theirs = by(&[seat], Deed::Upgrade);
        assert!(theirs > games.len(), "{seat:?} upgrades {theirs}");
    }
    let last_round = |events: &[Event]| {
        let mut rounds = events.split(|event| *event == Event::RoundClosed);
        let is_buy = |it: &&Event| {
            matches!(
                it,
                Event::Did {
                    deed: Deed::Buy,
                    ..
                }
            )
        };
        rounds
            .nth(8)
            .map_or(0, |last| last.iter().filter(is_buy).count())
    };
    // An even share of the nine rounds would be 11%.
    let late: usize = games.iter().map(|(events, _)| last_round(events)).sum();
    assert!(
        late * 10 < bought,
        "{late} of {bought} humans in the last round"
    );
}

fn worker(colony: &mut Colony, plot: PlotId) -> &mut Worker {
    colony.plots[usize::from(plot.0)].human.as_mut().unwrap()
}

#[test]
fn each_temper_has_its_own_chores() {
    let rules = Rules::standard();
    let mut colony = colony();
    let hills = plots(&colony, Terrain::Hills);
    let (mine, near, far, theirs) = (hills[0], hills[1], hills[7], hills[2]);
    colony.prices = [10, 10, 10, 140];
    for plot in [mine, near, far] {
        give(&mut colony, plot, Some(Good::Alloy));
    }
    let rival = &mut colony.plots[usize::from(theirs.0)];
    (rival.owner, rival.human) = (Some(SeatId(0)), Some(Worker::new(Good::Nepeta)));
    let chores = |colony: &Colony, from| {
        Temper::ALL.map(|temper| temper.eye(BOT, colony, &rules).chore(from, true))
    };
    assert_eq!(chores(&colony, mine), [None; 3], "all is well and cheap");
    worker(&mut colony, theirs).plotting = Plotting::Yes;
    let theirs = Some((theirs, Input::Inspect));
    assert_eq!(chores(&colony, mine), [theirs, None, None]);
    for plot in [near, far] {
        worker(&mut colony, plot).plotting = Plotting::Yes;
    }
    for plot in [near, far] {
        let own = Some((plot, Input::Inspect));
        assert_eq!(chores(&colony, plot), [own, own, None], "its own first");
    }
    for plot in [near, far] {
        worker(&mut colony, plot).plotting = Plotting::No;
    }
    give(&mut colony, mine, Some(Good::Nepeta));
    let late = Some((mine, Input::Overwork));
    assert_eq!(chores(&colony, far), [theirs, late, None], "dear enough");
    let mut last = colony.clone();
    last.round = rules.rounds;
    assert_eq!(chores(&last, far), [theirs, None, None], "not on the last");
    worker(&mut colony, mine).is_overworked = true;
    assert_eq!(chores(&colony, far), [theirs, None, None], "once a round");
}

#[test]
fn a_bot_digs_its_own_out_first() {
    let rules = Rules::standard();
    let mut colony = colony();
    let [mine, empty] = [0, 1].map(|at| plots(&colony, Terrain::Flat)[at]);
    give(&mut colony, mine, Some(Good::Power));
    give(&mut colony, empty, None);
    colony.holdings[usize::from(BOT.0)].credits = 500;
    let mut turn = a_turn();
    turn.place = Place::Map(mine.middle());
    let digs = |turn: &Turn, colony: &Colony| {
        errand::input(turn, &Temper::Steward.eye(BOT, colony, &rules)) == Input::Act
    };
    assert!(!digs(&turn, &colony), "nobody is under sand");
    worker(&mut colony, mine).is_buried = true;
    assert!(digs(&turn, &colony));
    turn.clock = Clock::Running(rules.bots.trip_ticks);
    assert!(!digs(&turn, &colony), "without the time for an outfit");
    turn.clock = Clock::Running(900);
    colony.holdings[usize::from(BOT.0)].credits = 20;
    assert!(!digs(&turn, &colony), "or the money");
}

#[test]
fn a_bot_counts_on_nothing_from_under_sand() {
    let rules = Rules::standard();
    let mut colony = colony();
    let [mine, theirs] = [0, 1].map(|at| plots(&colony, Terrain::Fertile)[at]);
    give(&mut colony, mine, Some(Good::Rations));
    give(&mut colony, theirs, Some(Good::Rations));
    colony.plots[usize::from(theirs.0)].owner = Some(SeatId(1));
    let food = |colony: &Colony| {
        Temper::Steward.eye(BOT, colony, &rules).values().goods[Good::Rations as usize]
    };
    let before = food(&colony);
    worker(&mut colony, theirs).is_buried = true;
    assert!(food(&colony) > before, "there will be less of it");
    // In a glut that moves no price, and only its own needs count.
    colony.store = [500; 4];
    let before = food(&colony);
    worker(&mut colony, mine).is_buried = true;
    assert!(food(&colony) > before, "it makes none, so it is short");
    let patient = Temper::Steward
        .eye(BOT, &colony, &rules)
        .next_patient(9, 99);
    assert_eq!(patient, None);
}

#[test]
fn an_agitator_goes_for_the_nearest_human_of_whoever_is_ahead() {
    let rules = Rules::standard();
    let mut colony = colony();
    let hills = plots(&colony, Terrain::Hills);
    let (near, far, lower, mine) = (hills[1], hills[7], hills[2], hills[0]);
    // The bot itself is first, and then seats 2, 0 and 3.
    for (seat, standing) in [(0, 500), (1, 900), (2, 700), (3, 100)] {
        colony.holdings[seat].standing = standing;
    }
    give(&mut colony, mine, Some(Good::Alloy));
    let settle = |colony: &mut Colony, plot: PlotId, seat, human| {
        let plot = &mut colony.plots[usize::from(plot.0)];
        (plot.owner, plot.human) = (Some(SeatId(seat)), human);
    };
    let human = Some(Worker::new(Good::Alloy));
    settle(&mut colony, lower, 0, human);
    let victim = |colony: &Colony, from| {
        let eyes = Temper::ALL.map(|temper| temper.eye(BOT, colony, &rules));
        let [steward, monopolist, agitator] = eyes.map(|eye| {
            let chore = eye.chore(from, false);
            chore.filter(|(_, input)| *input == Input::Incite)
        });
        assert_eq!((steward, monopolist), (None, None));
        agitator.map(|(plot, _)| plot)
    };
    settle(&mut colony, near, 2, None);
    assert_eq!(
        victim(&colony, mine),
        Some(lower),
        "nobody at work is ahead"
    );
    for plot in [near, far] {
        settle(&mut colony, plot, 2, human);
    }
    assert_eq!(victim(&colony, near), Some(near));
    assert_eq!(victim(&colony, far), Some(far));
    worker(&mut colony, near).plotting = Plotting::Incited;
    assert_eq!(victim(&colony, near), Some(far), "once is enough");
    worker(&mut colony, far).plotting = Plotting::Incited;
    assert_eq!(victim(&colony, near), Some(lower));
    worker(&mut colony, lower).plotting = Plotting::Incited;
    assert_eq!(victim(&colony, near), None);
}

#[test]
fn stewards_calm_everyone_monopolists_work_theirs_late_and_agitators_incite() {
    let mut counts = [[0; 4]; 3];
    for seed in 0..12_u64 {
        let mut table = Table::new(Rules::standard(), seed);
        while table.game.view(BOT).phase != Phase::Over {
            let before = table.game.view(BOT);
            for event in table.tick() {
                let Event::Did {
                    seat,
                    deed,
                    plot: Some(plot),
                } = event
                else {
                    continue;
                };
                let is_own = before.colony.plot(plot).owner == Some(seat);
                let chore = match deed {
                    Deed::Overwork => 0,
                    Deed::Inspect { was_plotting } => {
                        assert!(was_plotting, "it only stops who plots");
                        1 + usize::from(!is_own)
                    }
                    Deed::Incite => 3,
                    _ => continue,
                };
                let temper = table.bots[usize::from(seat.0)].temper as usize;
                counts[temper][chore] += 1;
            }
        }
    }
    let [steward, monopolist, agitator] = counts;
    assert!(
        steward[0] == 0 && steward[1] > 0 && steward[2] > steward[1],
        "{counts:?}"
    );
    assert!(monopolist[0] > 12 && monopolist[1] > 0, "{counts:?}");
    assert_eq!((steward[3], &monopolist[2..]), (0, &[0; 2][..]));
    assert!(
        agitator[..3] == [0; 3] && agitator[3] > 12 * 4,
        "{counts:?}"
    );
}

/// The start of the bot's first turn.
pub(super) fn a_turn() -> Turn {
    let mut game = game(7);
    loop {
        match game.view(BOT).phase {
            Phase::Turn(turn) if turn.seat == BOT => return turn,
            _ => game.step(&[(SeatId(0), Input::Act)]),
        };
    }
}

#[test]
fn a_bot_with_nothing_better_to_do_goes_for_the_beacon() {
    let (rules, mut colony) = (Rules::standard(), colony());
    let (flat, hills) = (
        plots(&colony, Terrain::Flat)[0],
        plots(&colony, Terrain::Hills)[0],
    );
    let beacon = PlotId(1);
    give(&mut colony, flat, Some(Good::Power));
    (colony.beacon, colony.holdings[usize::from(BOT.0)].credits) = (Some(beacon), 0);
    // On its plot already, the cat has nowhere left to walk to.
    let any = a_turn();
    let fetches = |colony: &Colony, left| {
        let mut turn = any.clone();
        (turn.place, turn.clock) = (Place::Map(beacon.middle()), Clock::Running(left));
        errand::input(&turn, &Temper::Steward.eye(BOT, colony, &rules)) == Input::Act
    };
    let trip = rules.bots.trip_ticks;
    assert!(fetches(&colony, trip) && !fetches(&colony, trip - 1));
    colony.holdings[usize::from(BOT.0)].credits = 700;
    give(&mut colony, hills, None);
    assert!(
        !fetches(&colony, 2 * trip),
        "a human for its plot comes first"
    );
}
