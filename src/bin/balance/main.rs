//! Plays many games of bots and measures them against the targets the numbers
//! in `rules.ron` are tuned for. Exits with 1 when one is missed.

mod events;
mod survey;
#[cfg(test)]
mod tests;

use std::io::{self, Write};
use std::process::ExitCode;

use sapien::bots::Temper;
use sapien::sim::{Difficulty, Mode, Race, WorldId};
use survey::{Seats, Tally, Twist};

const USAGE: &str = "Balance: plays games of bots and measures them.

Usage: balance [--mode <name>] [--world <name>] [--games <n>] [--seed <n>]

Options:
  --mode <name>   Only games of one mode: standard, quick or campaign (all)
  --world <name>  Only games on one world, such as desert or penal-colony (all).
                  A campaign begins there
  --games <n>     How many games to play on each, or how many campaigns (2000).
                  The races' rates count as many more
  --seed <n>      The first game's seed, and each game after it has the next (0)";

/// Which modes and worlds to play, how many games of each, and the first one's seed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Order {
    mode: Option<Mode>,
    world: Option<WorldId>,
    games: u64,
    seed: u64,
}

/// A measure, and what it has to lie between.
#[derive(Debug, Clone, PartialEq)]
struct Target {
    name: String,
    value: f64,
    least: f64,
    most: f64,
}

impl Target {
    fn is_met(&self) -> bool {
        (self.least..=self.most).contains(&self.value)
    }
}

/// Reads the arguments after the program's name, or returns `None` when they
/// make no sense.
fn order(args: &[String]) -> Option<Order> {
    let mut order = Order {
        mode: None,
        world: None,
        games: 2000,
        seed: 0,
    };
    for pair in args.chunks(2) {
        let [name, value] = pair else { return None };
        match name.as_str() {
            "--mode" => order.mode = Some(mode(value)?),
            "--world" => order.world = Some(world(value)?),
            "--games" => order.games = value.parse().ok().filter(|games| *games > 0)?,
            "--seed" => order.seed = value.parse().ok()?,
            _ => return None,
        }
    }
    Some(order)
}

/// The mode of this name, as an argument has it.
fn mode(name: &str) -> Option<Mode> {
    let is_it = |mode: &Mode| mode.name().eq_ignore_ascii_case(name);
    Mode::ALL.into_iter().find(is_it)
}

/// The world of this name, as an argument has it.
fn world(name: &str) -> Option<WorldId> {
    let is_it = |id: &WorldId| id.name().replace(' ', "-").eq_ignore_ascii_case(name);
    WorldId::ALL.into_iter().find(is_it)
}

/// A measure of this name, and what it has to lie between.
fn target(name: &str, value: f64, (least, most): (f64, f64)) -> Target {
    Target {
        name: name.into(),
        value,
        least,
        most,
    }
}

/// How often the humans are to rise. Those of the Penal colony do so more than others.
fn uprisings((mode, id): (Mode, Option<WorldId>), tally: &Tally) -> Vec<Target> {
    let is_restless = id == Some(WorldId::PenalColony);
    let limits: &[_] = match mode {
        Mode::Quick if is_restless => &[(0.0, 20.0)],
        Mode::Quick => &[(35.0, 60.0)],
        Mode::Standard if is_restless => &[(0.0, 5.0), (15.0, 35.0), (60.0, 85.0)],
        Mode::Standard | Mode::Campaign => &[(5.0, 20.0), (40.0, 65.0), (25.0, 50.0)],
    };
    let names = [
        "No uprising, of 100 games",
        "One uprising, of 100",
        "Two or more, of 100",
    ];
    let measured = names.into_iter().zip(tally.risings()).zip(limits);
    measured
        .map(|((name, share), limits)| target(name, share, *limits))
        .collect()
}

/// What the numbers of a mode are tuned for, on one world or on each in turn.
fn targets((mode, id): (Mode, Option<WorldId>), tally: &Tally) -> Vec<Target> {
    let spread = match mode {
        Mode::Standard => (65.0, 85.0),
        Mode::Quick | Mode::Campaign => (70.0, 90.0),
    };
    let mut targets = vec![
        target("Traded between players, %", tally.traded(), (25.0, 100.0)),
        target("Last place over first, %", tally.spread(), spread),
    ];
    let wins = Temper::ALL.into_iter().zip(tally.wins());
    targets.extend(wins.map(|(temper, share)| {
        let name = format!("{} wins, of 100 seats", temper.name());
        target(&name, share, (15.0, 35.0))
    }));
    targets.extend(uprisings((mode, id), tally));
    let humans = if mode == Mode::Quick {
        (3.0, 10.0)
    } else {
        (5.0, 10.0)
    };
    targets.push(target("Humans win, of 100", tally.humans(), humans));
    if mode == Mode::Campaign {
        targets.push(target(
            "First after a world wins",
            tally.led(),
            (40.0, 60.0),
        ));
    }
    targets
}

/// How often each race wins. A quick game evens out less.
fn race_targets(mode: Mode, races: [Seats; 9]) -> impl Iterator<Item = Target> {
    let wins = Race::ALL.into_iter().zip(races);
    wins.map(move |(race, seats)| {
        let limits = match (race, mode) {
            (Race::Stray, Mode::Quick) => (10.0, 22.0),
            (Race::Stray, _) => (10.0, 20.0),
            (_, Mode::Standard) => (20.0, 30.0),
            _ => (20.0, 32.0),
        };
        let name = format!("{} wins, of 100 seats", race.name());
        target(&name, seats.wins(), limits)
    })
}

/// How often the bots that are not as the others win: one at another difficulty, two that
/// work their humans late, or two that have soup for them. From a quarter as many games
/// for each, which `races` counts too.
fn duels(id: WorldId, order: Order, races: &mut [Seats; 9]) -> Vec<Target> {
    let games = (order.games / 4).max(1);
    let seeds = order.seed..order.seed.saturating_add(games);
    let duels = [
        (
            "Lenient bot wins, of 100",
            Twist::Odd(Difficulty::Lenient),
            (0.0, 20.0),
        ),
        (
            "Ruthless bot wins, of 100",
            Twist::Odd(Difficulty::Ruthless),
            (30.0, 100.0),
        ),
        ("Two that overwork win", Twist::Overtime, (40.0, 60.0)),
        ("Two that serve soup win", Twist::Soup, (40.0, 60.0)),
    ];
    let duel = |(name, twist, limits)| {
        let tally = survey::play((Mode::Standard, Some(id)), seeds.clone(), twist);
        for (race, more) in races.iter_mut().zip(tally.races) {
            race.add(more);
        }
        target(name, tally.odd(), limits)
    };
    duels.into_iter().map(duel).collect()
}

fn report(name: &str, tally: &Tally, targets: &[Target]) -> io::Result<()> {
    let mut out = io::stdout().lock();
    writeln!(out, "{name}\n")?;
    for target in targets {
        let verdict = if target.is_met() { "ok" } else { "MISSED" };
        writeln!(
            out,
            "{:<30}{:>6.1}  {:>3} to {:<3}  {verdict}",
            target.name, target.value, target.least, target.most
        )?;
    }
    writeln!(out, "\n{tally}\n")
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(order) = order(&args) else {
        // Nothing useful is left to do if stderr is gone too.
        let _ = writeln!(io::stderr(), "{USAGE}");
        return ExitCode::from(2);
    };
    let modes = Mode::ALL.into_iter();
    let modes = modes.filter(|mode| order.mode.is_none_or(|only| only == *mode));
    // Every one is measured, also after one that missed.
    let missed = modes.flat_map(|mode| surveys(mode, order.world));
    let missed = missed.filter(|what| !is_balanced(*what, order)).count();
    ExitCode::from(u8::from(missed > 0))
}

/// What is measured of a mode: each world by itself, or campaigns that begin on every world.
fn surveys(mode: Mode, only: Option<WorldId>) -> Vec<(Mode, Option<WorldId>)> {
    if mode == Mode::Campaign {
        return vec![(mode, only)];
    }
    let worlds = WorldId::ALL.into_iter();
    let worlds = worlds.filter(|id| only.is_none_or(|only| only == *id));
    worlds.map(|id| (mode, Some(id))).collect()
}

/// Measures games of a mode, says what came of them and returns whether they meet their
/// targets.
fn is_balanced((mode, id): (Mode, Option<WorldId>), order: Order) -> bool {
    let games = match mode {
        Mode::Standard => order.games,
        // No duels follow, so the races count as many games as Standard's do with them.
        Mode::Quick | Mode::Campaign => order.games.saturating_mul(2),
    };
    let seeds = order.seed..order.seed.saturating_add(games);
    let tally = survey::play((mode, id), seeds, Twist::None);
    let mut targets = targets((mode, id), &tally);
    let mut races = tally.races;
    let duels = match id {
        Some(id) if mode == Mode::Standard => duels(id, order, &mut races),
        _ => Vec::new(),
    };
    targets.extend(race_targets(mode, races));
    targets.extend(duels);
    let place = id.map_or("Every world in turn", WorldId::name);
    let name = match mode {
        Mode::Standard => place.to_owned(),
        Mode::Quick | Mode::Campaign => format!("{}: {place}", mode.name()),
    };
    report(&name, &tally, &targets).is_ok() && targets.iter().all(Target::is_met)
}
