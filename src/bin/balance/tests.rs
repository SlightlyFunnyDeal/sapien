//! What the survey adds up, and what counts as a target met.

use super::*;
use sapien::sim::{Good, SeatId};

const HERE: (Mode, Option<WorldId>) = (Mode::Standard, Some(WorldId::Temperate));

#[test]
fn the_sums_of_a_few_games_hold_together() {
    let tally = survey::play(HERE, 0..3, Twist::None);
    assert_eq!((tally.games, tally.rounds), (3, 27));
    assert_eq!(tally.tempers.map(|it| it.won).iter().sum::<u64>(), 3);
    let taken = tally.tempers.map(|it| it.taken);
    assert_eq!(taken, [4; 3], "each temper has as many seats");
    assert_eq!(tally.colonies.len(), 3);
    assert!((1.0..100.0).contains(&tally.traded()));
    assert!((1.0..=100.0).contains(&tally.spread()));
    for good in tally.goods {
        assert!(good.unsold <= good.made + 20 * 3, "{good:?}");
    }
    assert_eq!(targets(HERE, &tally).len(), 9);
    assert_eq!(tally.odd_won, 0, "no odd bot");
    let races = tally.races.into_iter();
    let (taken, won) = races.fold((0, 0), |all, it| (all.0 + it.taken, all.1 + it.won));
    assert_eq!((taken, won), (12, 3), "every seat is of a race");
    let events = tally.events;
    assert_eq!(events.colony.iter().sum::<u64>(), 27, "one a round");
    assert!(events.good + events.bad > 0);
    assert!(events.lit >= events.salvaged && events.salvaged > 0);
}

#[test]
fn a_bot_at_another_difficulty_changes_the_game() {
    let (standard, ruthless) = (
        survey::play(HERE, 0..1, Twist::None),
        survey::play(HERE, 0..1, Twist::Odd(Difficulty::Ruthless)),
    );
    assert_ne!(
        standard.colonies, ruthless.colonies,
        "same seed, other play"
    );
    assert!(ruthless.odd_won <= 1);
    assert_eq!(
        [4, 5, 6, 7].map(|seed| survey::odd_seats(seed, Twist::Odd(Difficulty::Lenient))),
        SeatId::ALL.map(|seat| vec![seat]),
        "each seat in turn"
    );
}

#[test]
fn two_of_four_work_late_or_serve_soup_and_each_pair_as_often() {
    let mut seats = [0; 4];
    for seed in 0..18 {
        let odd = survey::odd_seats(seed, Twist::Overtime);
        assert!(odd.len() == 2 && odd[0] != odd[1]);
        for seat in odd {
            seats[usize::from(seat.0)] += 1;
        }
    }
    assert_eq!(seats, [9; 4]);
    let tally = survey::play(HERE, 0..18, Twist::Overtime);
    assert!(tally.odd_won > 0 && tally.odd_won < 18, "{}", tally.odd_won);
    let usual = survey::play(HERE, 0..18, Twist::None);
    assert_eq!(usual.odd_won, 0);
    assert!(tally.unrest.overworked > usual.unrest.overworked);
    let soup = survey::play(HERE, 0..18, Twist::Soup);
    assert!(soup.odd_won > 0 && soup.odd_won < 18, "{}", soup.odd_won);
    assert!(0 < soup.unrest.soup && soup.unrest.soup < usual.unrest.soup);
    assert!(usual.humans_worth > 0 && usual.humans_won < 18);
    assert_eq!(usual.risings.iter().sum::<u64>(), 18);
}

#[test]
fn the_races_games_count_the_duels_too_and_a_stray_is_to_win_less() {
    let mut races = [Seats::default(); 9];
    let order = Order {
        mode: None,
        world: None,
        games: 4,
        seed: 0,
    };
    assert_eq!(duels(WorldId::Temperate, order, &mut races).len(), 4);
    assert_eq!(races.iter().map(|it| it.taken).sum::<u64>(), 16);
    races[Race::Stray as usize] = Seats { taken: 8, won: 1 };
    let targets: Vec<_> = race_targets(Mode::Standard, races).collect();
    assert_eq!(targets.len(), 9);
    assert_eq!((targets[8].value, targets[8].is_met()), (12.5, true));
    assert_eq!((targets[7].least, targets[7].most), (20.0, 30.0));
}

#[test]
fn only_the_penal_colony_is_to_have_more_uprisings() {
    let tally = Tally::default();
    let most = |id| {
        let targets = targets((Mode::Standard, Some(id)), &tally);
        let more = targets
            .into_iter()
            .find(|it| it.name.starts_with("Two or more"));
        more.map(|it| (it.least, it.most))
    };
    let usual = Some((25.0, 50.0));
    for id in WorldId::ALL {
        let is_restless = id == WorldId::PenalColony;
        let expected = if is_restless {
            Some((60.0, 85.0))
        } else {
            usual
        };
        assert_eq!(most(id), expected);
    }
}

#[test]
fn a_campaign_is_measured_as_one_game_on_three_worlds() {
    let tally = survey::play((Mode::Campaign, None), 0..7, Twist::None);
    assert_eq!((tally.games, tally.rounds), (7, 7 * 27));
    assert_eq!(
        tally.risings.iter().sum::<u64>(),
        21,
        "one of these a world"
    );
    assert!((1..7).contains(&tally.led), "{}", tally.led);
    let name = |target: &Target| target.name.clone();
    let what = (Mode::Campaign, None);
    let last = targets(what, &tally).last().map(name);
    assert_eq!(last.as_deref(), Some("First after a world wins"));
    let quick = survey::play((Mode::Quick, Some(WorldId::Desert)), 0..2, Twist::None);
    assert_eq!((quick.games, quick.rounds, quick.led), (2, 10, 0));
    assert_eq!(quick.goods[Good::Nepeta as usize].made, 0);
}

#[test]
fn each_mode_is_measured_on_every_world_and_campaigns_once() {
    let count = |mode, only| surveys(mode, only).len();
    assert_eq!(Mode::ALL.map(|mode| count(mode, None)), [7, 7, 1]);
    let desert = Some(WorldId::Desert);
    assert_eq!(Mode::ALL.map(|mode| count(mode, desert)), [1; 3]);
    assert_eq!(surveys(Mode::Campaign, desert), [(Mode::Campaign, desert)]);
}

#[test]
fn a_target_is_met_from_its_least_to_its_most() {
    let met = |value| {
        let name = String::new();
        let (least, most) = (15.0, 35.0);
        Target {
            name,
            value,
            least,
            most,
        }
        .is_met()
    };
    assert_eq!(
        [14.9, 15.0, 35.0, 35.1].map(met),
        [false, true, true, false]
    );
}

#[test]
fn the_arguments_say_how_many_games_from_which_seed() {
    let read = |text: &str| {
        let args: Vec<String> = text.split_whitespace().map(str::to_owned).collect();
        order(&args).map(|order| (order.games, order.seed))
    };
    assert_eq!(read(""), Some((2000, 0)));
    assert_eq!(read("--seed 9 --games 5"), Some((5, 9)));
    let world = |name: &str| {
        let args = ["--world", name].map(str::to_owned);
        order(&args).map(|order| order.world)
    };
    assert_eq!(world("desert"), Some(Some(WorldId::Desert)));
    assert_eq!(world("penal-colony"), Some(Some(WorldId::PenalColony)));
    assert_eq!(world("moon"), None);
    let mode = |name: &str| {
        let args = ["--mode", name].map(str::to_owned);
        order(&args).map(|order| order.mode)
    };
    assert_eq!(mode("campaign"), Some(Some(Mode::Campaign)));
    assert_eq!(mode("long"), None);
    for nonsense in ["--games", "--games none", "--games 0", "--help", "5 5"] {
        assert_eq!(read(nonsense), None, "{nonsense}");
    }
}
