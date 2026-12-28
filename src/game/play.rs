//! The running game: where it is, and the clock that turns frame time into
//! ticks.

mod far;
mod places;
mod source;

pub(in crate::game) use places::{Walker, pixels};

use std::time::Duration;

use bevy_app::App;
use bevy_ecs::prelude::{Res, ResMut, Resource};
use bevy_time::Time;

use super::GamePlugin;
use super::faces::Faces;
use super::online::Made;
use super::scenes::cast::Stock;
use super::settings::Settings;
use source::Source;

pub(in crate::game) use crate::host::TICK;
use crate::host::{Far, Host, Kept, Phrase, Player, Update, temper};
use crate::sim::{
    Cat, Crowd, Event, Input, Lot, Market, Opening, Phase, PlotId, Rules, SEATS, SeatId, Stage,
    Uprising, UprisingStage, View, World,
};

/// The most ticks one frame runs. A longer wait is dropped, so a tab left
/// hidden or a stalled terminal comes back where it was and does not
/// fast-forward.
const MAX_TICKS_PER_FRAME: u32 = 5;

/// How long the traders have the final standings to themselves.
const REVEAL: Duration = Duration::from_secs(3);

/// The seat this client plays.
pub(in crate::game) const SEAT: SeatId = SeatId::FIRST;

/// What to call the trader in `seat`: "You", or the colour of their suit.
pub(in crate::game) const fn name(seat: SeatId, view: &View) -> &'static str {
    if seat.0 == SEAT.0 {
        "You"
    } else {
        view.colony.cats[seat.0 as usize].suit.name()
    }
}

/// How many times as fast bots' turns may go by, slowest first.
pub(in crate::game) const SPEEDS: [u32; 3] = [1, 2, 4];

/// The game being played, and how far the clock is into the next tick.
#[derive(Resource, Debug)]
pub(in crate::game) struct Play {
    source: Source,
    /// How far away the next game is opened, there and back. Not at all for one here.
    lag: Duration,
    seed: u64,
    /// The rules as given, before the settings chosen on the title.
    given: Rules,
    /// The rules this game is played by, without what a world changes and as they are on
    /// the one it is on.
    anywhere: Rules,
    rules: Rules,
    /// What it was opened with.
    opening: Opening,
    /// Who played when it began, by seat.
    players: [Player; SEATS],
    /// Ticks played in the games before this one.
    past: u64,
    carry: Duration,
    /// What this client's seat may know now, and what it knew a tick ago.
    now: View,
    before: View,
    /// What happened this frame.
    events: Vec<Event>,
    /// The seats that a bot or a person took over this frame.
    moved: Vec<SeatId>,
    /// What people said since this frame began, and from which seat.
    heard: Vec<(SeatId, Phrase)>,
    faces: Faces,
    stock: Stock,
    /// How long the final standings have been up.
    since_end: Duration,
    /// How many times as fast bots' turns go by.
    pub speed: u32,
}

/// Who plays, by seat, with the person as `cat`.
fn players(cat: Cat) -> [Player; SEATS] {
    let mut players = SeatId::ALL.map(|seat| Player::Bot(temper(seat)));
    players[usize::from(SEAT.0)] = Player::Person(cat);
    players
}

impl Play {
    /// A game opened as the settings are at first.
    #[cfg(test)]
    pub fn new(given: Rules, seed: u64, cat: Cat) -> Self {
        let started = (Opening::default(), players(cat));
        Self::with(&given, started, seed, Duration::ZERO)
    }

    /// A game that is opened with this for these players, `lag` away.
    fn with(
        given: &Rules,
        (opening, players): (Opening, [Player; SEATS]),
        seed: u64,
        lag: Duration,
    ) -> Self {
        let anywhere = opening.rules(given);
        let world = World::of(opening.world);
        let rules = anywhere.on(&world);
        let host = Host::new(anywhere.clone(), &world, players, seed);
        let now = host.view(SEAT);
        Self {
            source: Source::new(host, lag),
            lag,
            seed,
            given: given.clone(),
            anywhere,
            rules,
            opening,
            players,
            past: 0,
            carry: Duration::ZERO,
            before: now.clone(),
            now,
            events: Vec::new(),
            moved: Vec::new(),
            heard: Vec::new(),
            faces: Faces::default(),
            stock: Stock::default(),
            since_end: Duration::ZERO,
            speed: 1,
        }
    }

    /// The game that was kept, as far as it got. There is none if it comes to something
    /// else by the rules as they are now.
    pub fn again(given: &Rules, kept: &Kept) -> Option<Self> {
        let started = (kept.opening, kept.players);
        let mut play = Self::with(given, started, kept.log.seed(), Duration::ZERO);
        let Source::Here(host) = &mut play.source else {
            return None;
        };
        host.replay(&kept.log, |host, events| {
            let view = host.view(SEAT);
            play.faces.follow(&view, events);
            play.stock.take(&view);
        });
        let is_same = host.mark() == kept.mark;
        play.now = host.view(SEAT);
        // While what was before is still the world it began on.
        play.settle();
        play.before = play.now.clone();
        is_same.then_some(play)
    }

    /// What it takes to play this game again, up to now, if it is here.
    pub fn record(&self) -> Option<Kept> {
        let Source::Here(host) = &self.source else {
            return None;
        };
        Some(Kept {
            opening: self.opening,
            players: self.players,
            log: host.log().clone(),
            mark: host.mark(),
        })
    }

    /// Whether somebody else runs the game. It can't be held, hurried or kept then.
    pub const fn is_far(&self) -> bool {
        matches!(self.source, Source::Far(_))
    }

    /// Asks the rules for something.
    pub fn say(&mut self, input: Input) {
        self.source.say(input, self.now.tick);
    }

    /// What decides everything left to chance in this game.
    pub const fn seed(&self) -> u64 {
        self.seed
    }

    /// Opens this game again with the person's trader as `cat` and as the settings
    /// have it.
    pub fn dress(&mut self, cat: Cat, settings: Settings) {
        self.put_on(Self::with(
            &self.given,
            (settings.opening(), players(cat)),
            self.seed,
            self.lag,
        ));
    }

    /// Opens another game, with the same rivals on the next seed's map of the same
    /// world. Returns the line of the one before, if that was far away.
    pub fn start_over(&mut self) -> Option<Far> {
        let (started, seed) = ((self.opening, self.players), self.seed.wrapping_add(1));
        let before = self.put_on(Self::with(&self.given, started, seed, self.lag));
        match before.source {
            Source::Here(_) => None,
            Source::Far(far) => Some(*far),
        }
    }

    /// Goes on with a game that was left. Whoever walked then stops, as no key is
    /// held any more. Nothing is said to a cat that stands, as its turn's clock may
    /// still wait for a first key.
    pub fn resume(&mut self, left: Self) {
        self.put_on(left);
        if self.now.walking.is_some() {
            self.say(Input::Walk(None));
        }
    }

    /// Puts `other` in this game's place, keeping the clock, the bots' speed and how far
    /// away the next one is opened. Returns this one.
    fn put_on(&mut self, other: Self) -> Self {
        let other = Self {
            past: self.ticks(),
            speed: self.speed,
            lag: self.lag,
            ..other
        };
        std::mem::replace(self, other)
    }

    /// How many ticks have been played in all. Unlike a view's own count it
    /// never goes back, so what was timed by it in one game has passed in the
    /// next.
    pub const fn ticks(&self) -> u64 {
        self.past + self.now.tick
    }

    pub const fn rules(&self) -> &Rules {
        &self.rules
    }

    /// The rules as given, before the settings chosen on the title.
    pub const fn given(&self) -> &Rules {
        &self.given
    }

    /// What this client's seat may know.
    pub const fn view(&self) -> &View {
        &self.now
    }

    /// What the trader in `seat` looks like.
    pub const fn cat(&self, seat: SeatId) -> Cat {
        self.now.colony.cats[seat.0 as usize]
    }

    /// The auction that is on, if one is.
    pub const fn market(&self) -> Option<&Market> {
        market(&self.now)
    }

    /// The plot for sale, while the map shows it before anyone bids.
    pub fn for_sale(&self) -> Option<PlotId> {
        let market = self.market()?;
        match (market.lot, market.stage) {
            (Lot::Plot(plot), Stage::Declare(_)) => Some(plot),
            _ => None,
        }
    }

    /// Whether a bot has the turn or the hunt.
    pub fn is_bots_turn(&self) -> bool {
        let is_bot = |seat: SeatId| !self.now.people[usize::from(seat.0)];
        self.acting().is_some_and(is_bot)
    }

    /// Whose turn or hunt it is, if it is someone's.
    pub fn acting(&self) -> Option<SeatId> {
        self.now.phase.acting()
    }

    /// Whether a bot plays that can be told to hurry.
    pub fn can_hurry(&self) -> bool {
        self.is_bots_turn() && !self.is_far()
    }

    /// Steps how fast bots' turns go by.
    pub fn change_speed(&mut self) {
        let at = SPEEDS.iter().position(|it| *it == self.speed);
        self.speed = SPEEDS[at.map_or(0, |at| (at + 1) % SPEEDS.len())];
    }

    /// What a new game on a server is made with, by these settings.
    pub const fn made(&self, settings: Settings) -> Made {
        (settings.opening(), self.speed > 1)
    }

    /// Whether the game goes by faster than at its own pace, or skips a tick.
    pub fn is_rushed(&self) -> bool {
        self.pace() != 1 || self.now.tick > self.before.tick + 1
    }

    /// How many times as fast the game goes by now, if it is here.
    pub fn pace(&self) -> u32 {
        if self.can_hurry() { self.speed } else { 1 }
    }

    /// What the humans got away with, once the final standings have been up for a
    /// moment.
    pub fn humans(&self) -> Option<Crowd> {
        self.now.humans.filter(|_| self.since_end >= REVEAL)
    }

    /// Everything this client has asked for in this game, if it is here.
    #[cfg(test)]
    pub fn said(&self) -> Vec<Input> {
        let record = self.record().expect("it is here");
        record.log.inputs().collect()
    }

    /// Puts something else on screen, until the next tick.
    #[cfg(test)]
    pub fn stage(&mut self, change: impl FnOnce(&mut View)) {
        change(&mut self.now);
        self.stock.take(&self.now);
        self.before = self.now.clone();
    }

    /// Lets the humans' moment come now.
    pub const fn reveal(&mut self) {
        self.since_end = REVEAL;
    }

    /// Shows the ticks that `elapsed` brings due, as far as they have come.
    pub fn run_frame(&mut self, elapsed: Duration) {
        self.events.clear();
        self.moved.clear();
        self.heard.clear();
        if self.now.phase == Phase::Over {
            self.since_end += elapsed;
        }
        let pace = self.pace();
        self.carry += match &mut self.source {
            Source::Here(_) => elapsed * pace,
            Source::Far(far) => {
                far.pass(elapsed);
                elapsed.mul_f32(far.pace())
            }
        };
        if self.has_next_begun() {
            return;
        }
        self.hear_room();
        for _ in 0..MAX_TICKS_PER_FRAME {
            if self.carry < TICK {
                break;
            }
            let updates = self.source.next(&self.rules);
            if updates.is_empty() {
                break;
            }
            self.carry -= TICK;
            for update in updates {
                self.show(update);
            }
        }
        self.carry = self.carry.min(TICK);
    }

    fn show(&mut self, Update { view, events, said }: Update) {
        self.faces.follow(&view, &events);
        self.stock.take(&view);
        self.events.extend(events);
        self.heard.extend(said);
        self.before = std::mem::replace(&mut self.now, view);
        self.moved.extend(self.changed_hands());
        self.settle();
    }

    /// Goes by the rules as they are on the world that is on screen.
    fn settle(&mut self) {
        let world = self.now.colony.world;
        if world != self.before.colony.world {
            self.rules = self.anywhere.on(&World::of(world));
        }
    }

    /// What happened this frame, oldest first.
    pub fn events(&self) -> &[Event] {
        &self.events
    }

    /// Which human is which.
    pub const fn faces(&self) -> &Faces {
        &self.faces
    }

    /// What the store and the Depot held before the event that is on.
    pub const fn stock(&self) -> Stock {
        self.stock
    }

    /// How much of the phase's clock is left, from 1 down to 0, if it has
    /// one.
    pub fn time_left(&self) -> Option<f32> {
        let (left, all) = match &self.now.phase {
            Phase::LandRush(rush) => (rush.left, self.rules.rush.ticks),
            Phase::Turn(turn) => (turn.left(), turn.ticks),
            Phase::Uprising(Uprising {
                stage: UprisingStage::Hunt(hunt),
                ..
            }) => {
                let rules = &self.rules.uprising;
                (hunt.clock.left(rules.hunt_ticks), rules.hunt_ticks)
            }
            Phase::Auction(market) => (market.left(), market.stage_ticks),
            _ => (self.now.reading()?, self.rules.standings.read_ticks),
        };
        Some(f32::from(left) / f32::from(all.max(1)))
    }
}

const fn market(view: &View) -> Option<&Market> {
    match &view.phase {
        Phase::Auction(market) => Some(market),
        _ => None,
    }
}

pub(in crate::game) fn advance(time: Res<Time>, mut play: ResMut<Play>) {
    play.run_frame(time.delta());
}

pub(in crate::game) fn install(app: &mut App, plugin: &GamePlugin) {
    let started = (Opening::default(), players(Cat::default()));
    app.insert_resource(Play::with(&plugin.rules, started, plugin.seed, plugin.lag));
}
