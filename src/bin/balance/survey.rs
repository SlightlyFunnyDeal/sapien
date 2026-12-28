//! Playing the games, and adding up what happened in them.

use std::fmt;
use std::ops::Range;
use std::thread;

use super::events::EventTally;
use sapien::bots::Temper;
use sapien::host::{Host, Player};
use sapien::sim::{
    Colony, Deed, Difficulty, Event, Good, Lot, Mode, Phase, Rules, SEATS, SeatId, View, World,
    WorldId,
};

/// What many games came to.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Tally {
    pub games: u64,
    pub rounds: u64,
    pub ticks: u64,
    /// Visits of humans to The Vet.
    pub upgrades: u64,
    pub unrest: UnrestTally,
    pub events: EventTally,
    /// Worlds played with no uprising, one, and two or more. A game is on one, but for a
    /// campaign.
    pub risings: [u64; 3],
    /// Humans caught in the hunts, and those who got away.
    pub caught: u64,
    pub escaped: u64,
    pub goods: [GoodTally; 4],
    pub tempers: [Seats; 3],
    pub races: [Seats; 9],
    /// What last place had of first, added up.
    spreads: f64,
    /// What each colony came to at the end.
    pub colonies: Vec<i32>,
    /// Games won by the bots that were not as the others, if there were any.
    pub odd_won: u64,
    /// Campaigns won by whoever led after the first world.
    pub led: u64,
    /// Games the humans came first in, and what they had at the end, added up.
    pub humans_won: u64,
    pub humans_worth: u64,
}

/// Seats taken, and games won from them.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Seats {
    pub taken: u64,
    pub won: u64,
}

impl Seats {
    pub fn add(&mut self, other: Self) {
        self.taken += other.taken;
        self.won += other.won;
    }

    /// Games won of 100 seats.
    pub fn wins(self) -> f64 {
        percent(self.won, self.taken)
    }
}

/// What sets some of a game's bots apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Twist {
    /// Nothing does.
    None,
    /// One plays at this difficulty and the others at Standard.
    Odd(Difficulty),
    /// Two have their humans work late where it pays and two never do,
    /// whatever their tempers.
    Overtime,
    /// Two have soup for their humans and two never do.
    Soup,
}

/// What the humans were up to.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct UnrestTally {
    /// Rounds in each mood, from calm to furious.
    pub moods: [u64; 4],
    /// Plots overworked, and plotters stopped.
    pub overworked: u64,
    pub calmed: u64,
    /// Units of Alloy stolen, and plots sabotaged.
    pub stolen: u64,
    pub sabotaged: u64,
    /// Units of Nepeta that went into soup.
    pub soup: u64,
}

/// What became of one good, in units.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct GoodTally {
    pub made: u64,
    /// Traded between players, and with the store.
    pub between: u64,
    pub with_store: u64,
    /// How many cats, humans and plots went without when upkeep was paid.
    pub short: u64,
    /// In the traders' hands at the end.
    pub unsold: u64,
    /// Its last prices, added up.
    pub prices: u64,
}

/// `part` of `whole`, in percent.
fn percent(part: u64, whole: u64) -> f64 {
    part as f64 * 100.0 / whole.max(1) as f64
}

impl UnrestTally {
    fn add(&mut self, other: Self) {
        for (rounds, more) in self.moods.iter_mut().zip(other.moods) {
            *rounds += more;
        }
        self.overworked += other.overworked;
        self.calmed += other.calmed;
        self.stolen += other.stolen;
        self.sabotaged += other.sabotaged;
        self.soup += other.soup;
    }

    /// What it came to in this many games.
    fn told(&self, games: f64) -> String {
        let rounds: u64 = self.moods.iter().sum();
        let [calm, uneasy, angry, furious] = self.moods.map(|mood| percent(mood, rounds));
        let each = |count: u64| count as f64 / games;
        format!(
            "Of 100 rounds {calm:.0} are calm, {uneasy:.0} uneasy, {angry:.0} angry and \
             {furious:.0} furious.\nA game has {:.1} plots overworked, {:.1} plotters stopped, \
             {:.1} Alloy stolen, {:.1} plots sabotaged and {:.1} Nepeta in soup.",
            each(self.overworked),
            each(self.calmed),
            each(self.stolen),
            each(self.sabotaged),
            each(self.soup)
        )
    }
}

impl Tally {
    /// How many of the units that changed hands did so between players.
    pub fn traded(&self) -> f64 {
        let between: u64 = self.goods.iter().map(|good| good.between).sum();
        let with_store: u64 = self.goods.iter().map(|good| good.with_store).sum();
        percent(between, between + with_store)
    }

    /// What last place has of what first has, on average.
    pub fn spread(&self) -> f64 {
        self.spreads * 100.0 / self.games.max(1) as f64
    }

    /// How many of its games each temper wins for each seat it takes.
    pub fn wins(&self) -> [f64; 3] {
        self.tempers.map(Seats::wins)
    }

    /// Of 100 worlds, those with no uprising, one, and two or more.
    pub fn risings(&self) -> [f64; 3] {
        let worlds = self.risings.iter().sum();
        self.risings.map(|count| percent(count, worlds))
    }

    /// Of 100 games, those the humans came first in.
    pub fn humans(&self) -> f64 {
        percent(self.humans_won, self.games)
    }

    /// Of 100 games, those won by the bots that were not as the others.
    pub fn odd(&self) -> f64 {
        percent(self.odd_won, self.games)
    }

    /// Of 100 campaigns, those won by whoever led after the first world.
    pub fn led(&self) -> f64 {
        percent(self.led, self.games)
    }

    /// Takes down what a tick brought, where `before` is how things stood.
    fn hear(&mut self, events: &[Event], before: &View, after: &View) {
        self.ticks += 1;
        for event in events {
            match (event, &before.phase) {
                (Event::Traded { buyer, seller, .. }, Phase::Auction(market)) => {
                    let Lot::Good(good) = market.lot else {
                        continue;
                    };
                    let good = &mut self.goods[good as usize];
                    if buyer.is_some() && seller.is_some() {
                        good.between += 1;
                    } else {
                        good.with_store += 1;
                    }
                }
                (Event::Short { good, units, .. }, _) => {
                    self.goods[*good as usize].short += u64::from(units.unsigned_abs());
                }
                (Event::Did { deed, .. }, _) => match deed {
                    Deed::Upgrade => self.upgrades += 1,
                    Deed::Overwork => self.unrest.overworked += 1,
                    Deed::Inspect { was_plotting: true } => self.unrest.calmed += 1,
                    _ => {}
                },
                (Event::Stolen { units, .. }, _) => {
                    self.unrest.stolen += u64::from(units.unsigned_abs());
                }
                (Event::Sabotaged { .. }, _) => self.unrest.sabotaged += 1,
                (Event::Fed { units, .. }, _) => {
                    self.unrest.soup += u64::from(units.unsigned_abs());
                }
                (Event::Caught { .. }, _) => self.caught += 1,
                (Event::Escaped { .. }, _) => self.escaped += 1,
                (Event::RoundClosed, _) => {
                    self.rounds += 1;
                    self.unrest.moods[after.colony.mood as usize] += 1;
                    self.harvest(&after.colony);
                }
                _ => {}
            }
        }
    }

    fn harvest(&mut self, colony: &Colony) {
        for plot in &colony.plots {
            if let Some(job) = plot.job() {
                self.goods[job as usize].made += u64::from(plot.produced);
            }
        }
    }

    /// Takes down how a game of these tempers ended.
    fn close(&mut self, view: &View, tempers: [usize; SEATS]) {
        self.games += 1;
        for (good, price) in Good::ALL.into_iter().zip(view.colony.prices) {
            let tally = &mut self.goods[good as usize];
            tally.unsold += u64::from(view.colony.in_hand(good).unsigned_abs());
            tally.prices += u64::from(price.unsigned_abs());
        }
        let (ranking, totals) = (view.leaders(), view.journey.totals());
        for (seat, temper) in tempers.into_iter().enumerate() {
            let won = u64::from(usize::from(ranking[0].0) == seat);
            let one = Seats { taken: 1, won };
            self.tempers[temper].add(one);
            self.races[view.colony.cats[seat].race as usize].add(one);
        }
        let standings = ranking.map(|seat| totals[usize::from(seat.0)]);
        self.spreads += f64::from(standings[SEATS - 1]) / f64::from(standings[0].max(1));
        self.colonies.push(standings.iter().sum());
        let humans = view.humans.expect("the game is over");
        self.humans_won += u64::from(humans.place(totals) == 0);
        self.humans_worth += u64::from(humans.worth.total().unsigned_abs());
    }

    fn add(mut self, other: Self) -> Self {
        self.games += other.games;
        self.rounds += other.rounds;
        self.ticks += other.ticks;
        self.upgrades += other.upgrades;
        self.unrest.add(other.unrest);
        self.events.add(other.events);
        self.caught += other.caught;
        self.escaped += other.escaped;
        for (games, more) in self.risings.iter_mut().zip(other.risings) {
            *games += more;
        }
        self.spreads += other.spreads;
        self.odd_won += other.odd_won;
        self.led += other.led;
        self.humans_won += other.humans_won;
        self.humans_worth += other.humans_worth;
        for (good, more) in self.goods.iter_mut().zip(other.goods) {
            good.made += more.made;
            good.between += more.between;
            good.with_store += more.with_store;
            good.short += more.short;
            good.unsold += more.unsold;
            good.prices += more.prices;
        }
        for (temper, more) in self.tempers.iter_mut().zip(other.tempers) {
            temper.add(more);
        }
        for (race, more) in self.races.iter_mut().zip(other.races) {
            race.add(more);
        }
        self.colonies.extend(other.colonies);
        self
    }
}

impl fmt::Display for Tally {
    fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
        writeln!(
            out,
            "A round          made between   store   short | at the end  unsold  price"
        )?;
        let rounds = self.rounds.max(1) as f64;
        let games = self.games.max(1) as f64;
        for (good, tally) in Good::ALL.into_iter().zip(self.goods) {
            let each = |units: u64| units as f64 / rounds;
            writeln!(
                out,
                "{:<13}{:>8.1}{:>8.1}{:>8.1}{:>8.1} |{:>20.1}{:>7.0}",
                good.name(),
                each(tally.made),
                each(tally.between),
                each(tally.with_store),
                each(tally.short),
                tally.unsold as f64 / games,
                tally.prices as f64 / games,
            )?;
        }
        let mut colonies = self.colonies.clone();
        colonies.sort_unstable();
        let at = |share: usize| colonies.get(colonies.len() * share / 100).unwrap_or(&0);
        writeln!(
            out,
            "\nA colony comes to {} in the middle, and to less than {} and {} in one game of ten \
             and nine.",
            at(50),
            at(10),
            at(90)
        )?;
        writeln!(out, "{}", self.unrest.told(games))?;
        writeln!(out, "{}", self.events.told(games))?;
        writeln!(
            out,
            "{:.0}% of the humans hunted are caught, and {:.1} get away in a game. The humans come \
             to {:.0}.",
            percent(self.caught, self.caught + self.escaped),
            self.escaped as f64 / games,
            self.humans_worth as f64 / games
        )?;
        let seconds = self.ticks as f64 / f64::from(sapien::sim::TICKS_PER_SECOND);
        write!(
            out,
            "{} games, {:.0} seconds a round, {:.1} visits to The Vet a game",
            self.games,
            seconds / rounds,
            self.upgrades as f64 / games
        )
    }
}

/// Plays a game for each seed, on every core, with some bots set apart by `twist`. Without a
/// world they begin on each in turn.
pub fn play((mode, id): (Mode, Option<WorldId>), seeds: Range<u64>, twist: Twist) -> Tally {
    let cores = thread::available_parallelism().map_or(1, usize::from);
    let rules = Rules::standard().played(Difficulty::Standard, mode);
    let world = |seed: u64| {
        let turn = seed % WorldId::ALL.len() as u64;
        World::of(id.unwrap_or(WorldId::ALL[turn as usize]))
    };
    thread::scope(|scope| {
        let workers: Vec<_> = (0..cores)
            .map(|core| {
                let mine = seeds.clone().skip(core).step_by(cores);
                scope.spawn(|| {
                    let games = mine.map(|seed| game((&world(seed), &rules), seed, twist));
                    games.fold(Tally::default(), Tally::add)
                })
            })
            .collect();
        let tallies = workers
            .into_iter()
            .map(|it| it.join().expect("no game panics"));
        tallies.fold(Tally::default(), Tally::add)
    })
}

/// Who is set apart in the game on `seed`: each seat in turn or, of the ways to
/// make two and two, each in turn once every temper has sat everywhere.
pub fn odd_seats(seed: u64, twist: Twist) -> Vec<SeatId> {
    const PAIRS: [[u8; 2]; 6] = [[0, 1], [0, 2], [0, 3], [1, 2], [1, 3], [2, 3]];
    match twist {
        Twist::None => Vec::new(),
        Twist::Odd(_) => vec![SeatId::ALL[(seed % SEATS as u64) as usize]],
        Twist::Overtime | Twist::Soup => {
            let round = seed / Temper::ALL.len() as u64;
            PAIRS[(round % PAIRS.len() as u64) as usize]
                .map(SeatId)
                .to_vec()
        }
    }
}

/// The rules as every bot of a [`Twist::Overtime`] game plays them: as keen on
/// working late as the keenest temper, or not at all.
fn overtime(rules: &Rules, works_late: bool) -> Rules {
    let mut rules = rules.clone();
    let bots = &mut rules.bots;
    let tempers = [&mut bots.steward, &mut bots.monopolist, &mut bots.agitator];
    let keenest = tempers.iter().filter_map(|temper| temper.overwork).min();
    for temper in tempers {
        temper.overwork = keenest.filter(|_| works_late);
    }
    rules
}

/// One game of four bots. Three seeds in a row deal each temper four seats, one
/// of each number.
fn game((world, rules): (&World, &Rules), seed: u64, twist: Twist) -> Tally {
    let tempers = SeatId::ALL.map(|seat| {
        let turn = seed + u64::from(seat.0);
        (turn % Temper::ALL.len() as u64) as usize
    });
    let players = tempers.map(|temper| Player::Bot(Temper::ALL[temper]));
    let mut host = Host::new(rules.clone(), world, players, seed);
    let odd = odd_seats(seed, twist);
    for seat in SeatId::ALL {
        let is_odd = odd.contains(&seat);
        match twist {
            Twist::Odd(difficulty) if is_odd => {
                // Only Standard has odd ones, so no mode's numbers go in twice.
                host.train(seat, &rules.played(difficulty, Mode::Standard));
            }
            Twist::Overtime => host.train(seat, &overtime(rules, is_odd)),
            Twist::Soup if !is_odd => {
                let mut rules = rules.clone();
                rules.bots.soup = None;
                host.train(seat, &rules);
            }
            _ => {}
        }
    }
    let mut tally = Tally::default();
    let mut view = host.view(SeatId::FIRST);
    let mut risings = 0;
    while view.phase != Phase::Over {
        let events = host.step();
        let after = host.view(SeatId::FIRST);
        let has_risen = events.iter().any(|event| matches!(event, Event::Rose(_)));
        risings += usize::from(has_risen);
        if after.journey.done.len() > view.journey.done.len() {
            tally.risings[risings.min(2)] += 1;
            risings = 0;
        }
        tally.hear(&events, &view, &after);
        tally.events.hear(&events, (&view, &after), &host);
        view = after;
    }
    tally.close(&view, tempers);
    let winner = view.leaders()[0];
    tally.odd_won = u64::from(odd.contains(&winner));
    let (worlds, at) = (&view.journey.done, usize::from(winner.0));
    let has_led = |first: [i32; SEATS]| first.iter().all(|other| *other <= first[at]);
    tally.led = u64::from(worlds.len() > 1 && has_led(worlds[0].standings));
    tally
}
