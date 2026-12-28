//! The rules. They count ticks and work in integers, never read a clock, and
//! touch no file, terminal or network, so the same inputs give the same game
//! on every platform.

mod beacon;
mod colony;
mod crowd;
mod dice;
mod difficulty;
mod edge;
mod event;
mod field;
mod foreseen;
mod happening;
mod incident;
mod journey;
mod market;
mod mode;
mod opening;
mod port;
mod production;
mod rules;
mod rush;
mod secrets;
mod soup;
mod standings;
#[cfg(test)]
mod tests;
mod turn;
mod turned;
mod unrest;
mod upkeep;
mod uprising;
mod vet;
mod view;
mod walk;
mod world;

pub use beacon::BeaconRules;
pub use colony::{Colony, Good, Holdings, PLOTS, Plot, PlotId, Plotting, Terrain, Worker, Worth};
pub use crowd::Crowd;
pub use difficulty::{Difficulties, Difficulty, Opening, Sharpness};
pub use edge::{Edge, Interest, Mind, Outfits};
pub use event::Event;
pub use happening::{ColonyEvent, EventRules, Happening};
pub use incident::{Cause, Gain, Incident, IncidentRules};
pub use journey::{Done, Journey};
pub use market::{CREDIT, Lot, Market, Meeting, Side, Stage, Trader, credits};
pub use mode::{Campaign, Mode, Modes, Quick};
pub use opening::{Cat, Flight, Race, Suit};
pub use port::{Area, CORRIDOR, CORRIDOR_WAY, Doors, Room, STALLS};
pub use production::{Production, ProductionRules};
pub use rules::{
    BotRules, Calms, GoodRules, MarketRules, OpeningRules, Rules, RushRules, SaleRules,
    StandingRules, TurnRules, UnrestRules, UprisingRules, Weights,
};
use rush::Keys;
pub use rush::{Claim, LandRush};
pub use turn::{Clock, Deed, Hands, Place, Refusal, Turn};
pub use unrest::Mood;
pub use uprising::{Haul, Hunt, Loose, Odds, Uprising, UprisingStage};
pub use vet::VISITS;
pub use view::View;
pub use walk::{COLUMNS, Direction, PLOT, Position, ROWS, SUBPIXELS, VIEW_HEIGHT, VIEW_WIDTH};
pub use world::{World, WorldId, WorldRules};

use serde::{Deserialize, Serialize};

use beacon::Salvage;
use dice::Chance;
use journey::{arrival, found};
use market::next_price;
use secrets::Secrets;
use turn::Around;

/// How many ticks the rules count in a second.
pub const TICKS_PER_SECOND: u32 = 20;

/// How many traders play.
pub const SEATS: usize = 4;

/// Which of the game's seats something belongs to, from 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeatId(pub u8);

impl SeatId {
    /// The first seat.
    pub const FIRST: Self = Self(0);
    /// Every seat, in order.
    pub const ALL: [Self; SEATS] = [Self(0), Self(1), Self(2), Self(3)];
}

/// Who plays from a seat. The rules only wait for people.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seat {
    /// Someone who reads what is to be read before going on, as the cat they chose.
    Person(Cat),
    /// Something that is always ready.
    Bot,
}

/// What a seat can ask of the rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Input {
    /// Walk in a direction until told otherwise, or stop with `None`. It moves
    /// whatever the phase has: a cursor, a cat, or a trader's line, for which
    /// up and down choose a side first.
    Walk(Option<Direction>),
    /// Do what there is to do: go on from what everybody reads, claim a plot, or
    /// whatever the place the cat is at offers.
    Act,
    /// Have the human on the plot under the cat work late.
    Overwork,
    /// See what the human on the plot under the cat is up to.
    Inspect,
    /// Stir up the human on the rival's plot under the cat.
    Incite,
}

/// What the game is doing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    /// The ship lands on the base, and the traders walk out of it.
    Arrival(Flight),
    /// Everyone reads how they stand.
    Standings {
        /// Ticks left to read it in, which only go by while several people do.
        left: u16,
    },
    /// The ship leaves, after the first table, or for the next world.
    Departure(Flight),
    /// Everyone races to a free plot.
    LandRush(LandRush),
    /// One trader shops and places humans.
    Turn(Turn),
    /// The humans have risen, and the traders hunt them.
    Uprising(Uprising),
    /// Something has happened to the whole colony, and is told.
    Happening {
        /// Ticks until all of it has been seen.
        scene: u16,
        /// Ticks left to read it in then, which only go by while several people do.
        left: u16,
    },
    /// Plots show what they made.
    Production(Production),
    /// One good is bought and sold, or one plot is.
    Auction(Market),
    /// The last round is over, and nothing moves any more.
    Over,
}

/// One game: its rules and everything they have decided so far.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Game {
    /// The rules without what a world changes, and as they are on this one.
    given: Rules,
    rules: Rules,
    seats: [Seat; SEATS],
    chance: Chance,
    tick: u64,
    walking: [Option<Direction>; SEATS],
    /// Which people have gone on from the phase, if it waits for them.
    ready: [bool; SEATS],
    colony: Colony,
    secrets: Secrets,
    journey: Journey,
    /// What the humans got away with on the worlds that are done.
    crowd: Crowd,
    phase: Phase,
}

impl Game {
    /// A game that starts on `world`, before its first round, the ship coming in to land. It is
    /// played by the rules as they are there, where `given` are without what any world
    /// changes.
    /// The seed decides everything left to chance, the bots' cats included.
    ///
    /// # Panics
    ///
    /// Panics if the world's port is not on the map.
    #[must_use]
    pub fn new(given: Rules, world: &World, seats: [Seat; SEATS], seed: u64) -> Self {
        let rules = given.on(world);
        let mut chance = Chance::new(seed);
        let cats = opening::dress(seats, &mut chance.races);
        let (colony, secrets) = found(world, cats, &rules, &mut chance);
        Self {
            phase: arrival(&rules),
            seats,
            chance,
            tick: 0,
            walking: [None; SEATS],
            ready: [false; SEATS],
            colony,
            secrets,
            journey: Journey::default(),
            crowd: Crowd::default(),
            given,
            rules,
        }
    }

    /// Plays one tick with the inputs that arrived for it, and returns what
    /// happened. An input for a seat that does not exist is ignored.
    ///
    /// # Panics
    ///
    /// Panics if the next world of a campaign does not parse, which a test rules out.
    pub fn step(&mut self, inputs: &[(SeatId, Input)]) -> Vec<Event> {
        let mut heard = [false; SEATS];
        let mut keys = Keys::holding(self.walking);
        for &(SeatId(seat), input) in inputs {
            let seat = usize::from(seat);
            if seat < SEATS {
                heard[seat] = true;
                keys.press(seat, input);
            }
        }
        self.walking = keys.held;
        self.tick += 1;
        let mut events = Vec::new();
        if !self.play(heard, &keys, &mut events) {
            self.phase = self.next_phase(&mut events);
            self.ready = [false; SEATS];
        }
        self.secrets.loot.hear(&events);
        events
    }

    /// Plays the phase for a tick, and returns whether it is still on.
    fn play(&mut self, heard: [bool; SEATS], keys: &Keys, events: &mut Vec<Event>) -> bool {
        let acted = keys.asked.map(|asked| asked.act);
        let readers = self.readers(acted);
        let (colony, rules) = (&mut self.colony, &self.rules);
        let is_on = match &mut self.phase {
            Phase::Arrival(flight) | Phase::Departure(flight) => flight.step(),
            Phase::Standings { left } => readers.read(left),
            Phase::LandRush(rush) => rush.step(keys, colony, rules, events),
            Phase::Turn(turn) => {
                let seat = usize::from(turn.seat.0);
                let mut around = Around {
                    colony,
                    secrets: &mut self.secrets,
                    rules,
                    dice: &mut self.chance.milk_bar,
                };
                let keys = (keys.held[seat], heard[seat], keys.asked[seat]);
                turn.step(keys, &mut around, events)
            }
            Phase::Uprising(uprising) => {
                let around = (colony, rules, &mut self.chance.uprising);
                uprising.step((keys.held, heard, acted), around, readers, events)
            }
            Phase::Happening { scene, left } => {
                *scene = scene.saturating_sub(1);
                *scene > 0 || readers.read(left)
            }
            Phase::Production(production) => {
                let around = (colony, &self.secrets, rules);
                return production.step(around, (readers, &mut self.ready), events);
            }
            Phase::Auction(market) => {
                // Up the screen is up in price.
                let climbs = keys.held.map(|way| way.map_or(0, |way| -way.axes().1));
                let is_on = market.step(climbs, &rules.market, events);
                market.settle(colony, events);
                is_on
            }
            Phase::Over => true,
        };
        is_on && !readers.skip()
    }

    /// What comes after the phase that just ended.
    fn next_phase(&mut self, events: &mut Vec<Event>) -> Phase {
        match &self.phase {
            Phase::Arrival(_) => self.standings(),
            Phase::Standings { .. } if self.colony.round == 0 || self.journey.next.is_some() => {
                Phase::Departure(Flight {
                    left: self.rules.opening.departure_ticks,
                })
            }
            Phase::Departure(_) if let Some(world) = self.journey.next.take() => {
                self.move_to(world)
            }
            Phase::Standings { .. } | Phase::Departure(_) => self.open_round(events),
            Phase::LandRush(_) => self.sale().unwrap_or_else(|| self.begin_turns(events)),
            Phase::Turn(turn) => {
                let next = self.colony.place_after(turn.seat);
                if next < SEATS {
                    return self.turn_of(next);
                }
                // Nobody buys before the next round's turns.
                self.colony.human_price = self.rules.turn.human_price.into();
                self.colony.beacon = None;
                self.happen(events)
            }
            Phase::Uprising(_) => self.after_uprising(events),
            Phase::Happening { .. } => {
                let happening = self.colony.happening.as_ref();
                let is_out = happening.is_some_and(|it| it.event == ColonyEvent::Jailbreak);
                let uprising = is_out.then(|| self.rise(events)).flatten();
                uprising.unwrap_or_else(|| self.produce(events))
            }
            Phase::Production(_) => {
                for good in Good::ALL {
                    let dice = &mut self.chance.prices;
                    self.colony.prices[good as usize] =
                        next_price(good, &self.colony, &self.rules, dice);
                }
                self.colony.count_standings(&self.rules);
                self.auction_from(0, events)
            }
            Phase::Auction(market) => match market.lot {
                Lot::Good(good) => self.auction_from(good as usize + 1, events),
                Lot::Plot(_) => self.begin_turns(events),
            },
            Phase::Over => Phase::Over,
        }
    }

    /// Everybody is calm again, and the round goes on where the uprising came in.
    fn after_uprising(&mut self, events: &mut Vec<Event>) -> Phase {
        self.secrets.unrest = self.rules.uprising.calm;
        for human in self.colony.humans_mut() {
            human.plotting = Plotting::No;
        }
        self.settle(events);
        // One that a jailbreak began comes after the round's event.
        if self.colony.happening.is_some() {
            self.produce(events)
        } else {
            self.secrets.put_off_jailbreak();
            self.happen(events)
        }
    }

    /// Starts the next round: the Depot restocks, and the traders line up with
    /// the lowest standing first.
    fn open_round(&mut self, events: &mut Vec<Event>) -> Phase {
        let colony = &mut self.colony;
        soup::serve((colony, &mut self.secrets), &self.rules, events);
        if colony.round > 0 {
            colony.pay_interest(&self.rules, events);
            let rules = &self.rules.turn;
            let alloy = &mut colony.store[Good::Alloy as usize];
            let arrivals =
                i32::from(rules.arrivals) + *alloy / i32::from(rules.alloy_per_arrival.get());
            colony.depot += arrivals.min(rules.most_arrivals.into());
            *alloy = (*alloy - i32::from(rules.port_alloy)).max(0);
        }
        colony.round += 1;
        happening::end(colony);
        self.secrets.forget();
        self.secrets.mind = colony.lend_mind(&self.rules, &mut self.chance.mind);
        // Shuffled first, and the sort keeps equals as they are.
        self.chance.order.shuffle(&mut colony.order);
        let standings = colony.holdings.map(|holding| holding.standing);
        let standing = |seat: &SeatId| standings[usize::from(seat.0)];
        colony.order.sort_by_key(standing);
        if colony.plots.iter().any(Plot::is_free) {
            Phase::LandRush(LandRush::new(colony.port, &self.rules))
        } else {
            self.begin_turns(events)
        }
    }

    /// The sale of a free plot, if chance has one this round and somebody can
    /// pay for it.
    fn sale(&mut self) -> Option<Phase> {
        let rules = &self.rules.market.sale;
        let is_free = |plot: &PlotId| self.colony.plot(*plot).is_free();
        let free: Vec<PlotId> = PlotId::all().filter(is_free).collect();
        // Both rolls are made every round, so a round without a sale leaves the
        // later ones as they were.
        let dice = &mut self.chance.sales;
        let (is_due, plot) = (dice.roll(rules.one_in.into()) == 0, dice.pick(&free)?);
        let mut purses = self.colony.holdings.iter().map(|holding| holding.credits);
        let can_sell = purses.any(|credits| credits >= rules.opening.into());
        (is_due && self.colony.round >= rules.first_round && can_sell)
            .then(|| Phase::Auction(Market::sell(plot, &self.colony, &self.rules.market)))
    }

    /// The first turn of the round, once the humans' mood is settled for it, or
    /// the uprising that takes the place of them all.
    fn begin_turns(&mut self, events: &mut Vec<Event>) -> Phase {
        self.settle(events);
        let chance = self.rules.uprising.chance(self.secrets.unrest);
        // Rolled every round, so a calm one leaves the later ones as they were.
        let is_due = self.chance.uprising.happens(chance);
        let uprising = is_due.then(|| self.rise(events)).flatten();
        for human in self.colony.humans_mut() {
            human.is_overworked = false;
        }
        if let Some(uprising) = uprising {
            return uprising;
        }
        let dice = &mut self.chance.beacon;
        self.secrets.salvage = Salvage::roll(&self.colony, &self.rules.beacon, dice);
        self.turn_of(0)
    }

    /// The humans rise, unless there are too few at work, and cost more in the next
    /// turns.
    fn rise(&mut self, events: &mut Vec<Event>) -> Option<Phase> {
        let rules = &self.rules.uprising;
        let uprising = Uprising::new(&mut self.colony, rules, &mut self.chance.uprising)?;
        events.push(Event::Rose(uprising.loose.len() as u8));
        self.colony.human_price = rules.dearer(self.rules.turn.human_price);
        Some(Phase::Uprising(uprising))
    }

    /// Settles the humans' mood by the Unrest there is.
    fn settle(&mut self, events: &mut Vec<Event>) {
        let chance = (&self.rules.unrest, &mut self.chance.unrest);
        unrest::settle(&mut self.colony, self.secrets.unrest, chance, events);
    }

    /// Something happens to the colony, unless the deck has run out.
    fn happen(&mut self, events: &mut Vec<Event>) -> Phase {
        let colony = (&mut self.colony, &mut self.secrets);
        let Some(event) = happening::draw(colony, &self.rules, &mut self.chance.events) else {
            return self.produce(events);
        };
        events.push(Event::Happened(event));
        Phase::Happening {
            scene: self.rules.events.ticks,
            left: self.rules.standings.read_ticks,
        }
    }

    /// Everyone eats, and the plots make something.
    fn produce(&mut self, events: &mut Vec<Event>) -> Phase {
        let colony = (&mut self.colony, &mut self.secrets);
        let dice = (&mut self.chance.luck, &mut self.chance.unrest);
        Phase::Production(Production::new(colony, &self.rules, dice, events))
    }

    /// The turn of whoever is `place` in the order.
    fn turn_of(&mut self, place: usize) -> Phase {
        let seat = self.colony.order[place];
        let chance = (&self.rules, &mut self.chance.incidents);
        let dealt = self.secrets.incidents.deal(seat, &self.colony, chance);
        let mut turn = Turn::new(seat, &self.colony, &self.rules);
        turn.begin_with(dealt, &mut self.colony);
        if self.secrets.mind == Some(seat) {
            turn.lend_mind(self.secrets.unrest, self.colony.edge(seat, &self.rules));
        }
        if let (true, Seat::Person(_)) = (turn.has_news(), self.seats[usize::from(seat.0)]) {
            turn.reading = self.rules.incidents.read_ticks;
        }
        Phase::Turn(turn)
    }

    /// The auction of the first good from `first` on that anyone has. When none
    /// is left come the standings or, after the last round, the end of the world.
    fn auction_from(&mut self, first: usize, events: &mut Vec<Event>) -> Phase {
        let mut left = Good::ALL.into_iter().skip(first);
        if let Some(good) = left.find(|good| Market::has_any(*good, &self.colony)) {
            return Phase::Auction(Market::open(good, &self.colony, &self.rules));
        }
        self.colony.count_standings(&self.rules);
        events.push(Event::RoundClosed);
        if self.colony.round >= self.rules.rounds {
            return self.end_world(events);
        }
        self.standings()
    }

    /// The table that says how everybody stands.
    const fn standings(&self) -> Phase {
        Phase::Standings {
            left: self.rules.standings.read_ticks,
        }
    }
}
