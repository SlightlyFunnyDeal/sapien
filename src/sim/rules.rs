//! The numbers the rules run on, read from `rules.ron`.

use std::num::NonZeroU16;

use ron::error::SpannedError;
use serde::Deserialize;

use super::beacon::BeaconRules;
use super::colony::Good;
use super::difficulty::Difficulties;
use super::edge::Edge;
use super::happening::EventRules;
use super::incident::IncidentRules;
use super::market::percent;
use super::mode::Modes;
use super::production::ProductionRules;
use super::vet::VISITS;

/// Every tunable value in the rules. None is a constant in code.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rules {
    /// How far a walking cat moves in one tick, in 1/256 of a pixel.
    pub walk_speed: u16,
    /// Credits each trader starts with.
    pub credits: u16,
    /// How many worlds a game goes to.
    pub worlds: u8,
    /// How many rounds it has on each.
    pub rounds: u32,
    /// Whether Nepeta is grown.
    pub has_nepeta: bool,
    /// What the modes other than Standard put in place of the numbers here.
    pub modes: Modes,
    /// How long the ship takes to land and to leave.
    pub opening: OpeningRules,
    /// What counts towards a standing, and how long the table stays.
    pub standings: StandingRules,
    /// The land rush.
    pub rush: RushRules,
    /// The traders' turns, and what the port sells.
    pub turn: TurnRules,
    /// What plots make.
    pub production: ProductionRules,
    /// What the humans mind, and what they do about it.
    pub unrest: UnrestRules,
    /// When the humans rise, and what comes of it.
    pub uprising: UprisingRules,
    /// What happens to the whole colony.
    pub events: EventRules,
    /// What happens to one trader.
    pub incidents: IncidentRules,
    /// The salvage beacon.
    pub beacon: BeaconRules,
    /// The auctions.
    pub market: MarketRules,
    /// What each race is good at, in the order of [`Race::ALL`](super::Race::ALL).
    pub races: [Edge; 9],
    /// How the bots weigh things.
    pub bots: BotRules,
    /// What the bots do differently at each difficulty but Standard.
    pub difficulty: Difficulties,
}

/// How long the ship takes to land and to leave, in ticks.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpeningRules {
    /// From the edge of the map down onto the base.
    pub flight_ticks: u16,
    /// For the traders to walk out to the first table.
    pub walk_ticks: u16,
    /// From the base up and off the map, after the first table.
    pub departure_ticks: u16,
}

/// What counts towards a standing, and how long the table stays.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StandingRules {
    /// Credits a plot counts for.
    pub plot: u16,
    /// Credits a placed human counts for.
    pub human: u16,
    /// Credits each of its upgrades adds to that.
    pub upgrades: [u16; VISITS],
    /// Credits a human who got away counts for, for the humans.
    pub escapee: u16,
    /// How long what everybody reads stays up when several people do: a summary, a report,
    /// an event or a harvest.
    pub read_ticks: u16,
    /// What all standings have to come to for the colony to end a game in the
    /// second grade, the third and the best, in credits.
    pub grades: [i32; 3],
}

impl StandingRules {
    /// Has a human who got away count for `share` percent of what they did.
    pub(in crate::sim) fn revalue(&mut self, share: u8) {
        let worth = percent(self.escapee.into(), share.into());
        self.escapee = worth.min(u16::MAX.into()) as u16;
    }

    /// How well a colony did whose standings come to this much, from 0 to 3.
    #[must_use]
    pub fn grade(&self, colony: i32) -> usize {
        self.grades.iter().filter(|least| colony >= **least).count()
    }
}

/// The numbers a land rush runs on.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RushRules {
    /// How long it lasts.
    pub ticks: u16,
    /// How long a held key takes from one plot to the next. A press moves at
    /// once.
    pub step_ticks: u16,
    /// How long after the first claim on a plot another counts as level.
    pub claim_ticks: u16,
}

/// The numbers a turn runs on, and the port's prices.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TurnRules {
    /// How long a turn lasts.
    pub ticks: u16,
    /// How long it lasts for a trader whose cat went unfed.
    pub short_ticks: u16,
    /// How long the clock waits for the first key.
    pub wait_ticks: u16,
    /// What a human costs.
    pub human_price: u16,
    /// What equipping one for a job costs.
    pub outfit_price: u16,
    /// What a survey costs.
    pub survey_price: u16,
    /// What each of a human's visits to The Vet takes, in units of Alloy.
    pub upgrade_alloy: [u16; VISITS],
    /// What the Informant takes for a word.
    pub tip_price: u16,
    /// The most the Milk Bar pays for each second left.
    pub milk_bar: u16,
    /// Humans in the Depot at first.
    pub depot: u16,
    /// Humans that arrive each round whatever the port has.
    pub arrivals: u16,
    /// How much Alloy in the port brings one more.
    pub alloy_per_arrival: NonZeroU16,
    /// The most that arrive in a round.
    pub most_arrivals: u16,
    /// Alloy the port uses each round.
    pub port_alloy: u16,
}

/// What the humans mind, in hundredths of a point of Unrest, and what they do
/// about it. Chances are in per mille.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnrestRules {
    /// How much there is as a game begins.
    pub start: i32,
    /// Each human at work, every round.
    pub human: u16,
    /// Each human who went unfed.
    pub unfed: u16,
    /// Each plot that went without Power.
    pub unpowered: u16,
    /// Each plot a trader overworks.
    pub overwork: u16,
    /// What inspecting a plotter takes off again.
    pub calmed: u16,
    /// Each human a trader incites.
    pub incite: u16,
    /// What each human who has soup takes off again.
    pub soup: u16,
    /// Where they turn uneasy, angry and furious.
    pub moods: [i32; 3],
    /// How likely each human is to start plotting in a round, for each whole
    /// point of Unrest.
    pub plotting: u16,
    /// How likely each trader is to lose one Alloy in a round.
    pub theft: u16,
    /// How likely it is that one plotter's plot makes nothing in a round.
    pub sabotage: u16,
    /// How many plots from the cat whose turn it is a plotter is heard, by its trader
    /// alone. `None` where everyone hears all of them.
    pub earshot: Option<u8>,
}

/// When the humans rise, the hunts that follow and what comes of them. Speeds
/// are in 1/256 of a pixel a tick, distances in pixels and times in ticks.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UprisingRules {
    /// The Unrest it can happen past, in hundredths of a point.
    pub from: i32,
    /// How much likelier each whole point past that makes it, in per mille.
    pub per_point: u16,
    /// How many of the humans at work leave, in percent.
    pub share: u16,
    /// How long it takes them to.
    pub outbreak_ticks: u16,
    /// How long each hunt is.
    pub hunt_ticks: u16,
    /// How long nothing moves after the last.
    pub dust_ticks: u16,
    /// How fast a cat on all fours is.
    pub hunt_speed: u16,
    /// How fast a human runs.
    pub run_speed: u16,
    /// A human sets out in one tick of this many.
    pub dawdle: u16,
    /// How close a cat comes before they run round it.
    pub scare: u16,
    /// How far a pounce reaches.
    pub reach: u16,
    /// How long a cat needs to get up after a catch.
    pub catch_ticks: u16,
    /// And after a miss.
    pub miss_ticks: u16,
    /// What a human makes, in Rations.
    pub rations: u16,
    /// The most units one who gets away takes along.
    pub loot: u16,
    /// The Unrest it leaves behind, in hundredths of a point.
    pub calm: i32,
    /// What a human costs in the next round, in percent of the usual price.
    pub price: u16,
    /// The highest chances, in per mille, that the Informant calls slim and
    /// fair.
    pub odds: (i32, i32),
}

/// What each bot cares about.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BotRules {
    /// Ticks between a bot's looks at the market. It acts on what it last
    /// saw.
    pub look_ticks: NonZeroU16,
    /// How far a bot's idea of a price strays from round to round, in percent
    /// either way.
    pub whim: u16,
    /// What a unit it needs comes to be worth as an auction closes, in percent
    /// of the market price.
    pub short_worth: u16,
    /// The longest it takes to get going in a land rush, in ticks.
    pub react_ticks: u16,
    /// What a plot has to make more in a round to be worth one more plot's
    /// walk, in credits.
    pub stroll: u16,
    /// How rich it hopes a plot is in Nepeta before a survey, in tenths.
    pub hunch: u16,
    /// Ticks it wants left before it sets out for another human.
    pub trip_ticks: u16,
    /// Units of Rations and Power it buys ahead for the next human.
    pub stock_ahead: u16,
    /// The most a unit of Nepeta may cost for it to want soup for all its humans and not
    /// only for those who plot, in credits, or `None` when it wants none.
    pub soup: Option<u16>,
    /// What another job has to bring more in a round before it sends a human
    /// back to the outfitters, in credits, beside the outfit's price.
    pub retrain_gain: u16,
    /// Rounds in which an outfit for a human who had one has to earn its price.
    pub outfit_rounds: NonZeroU16,
    /// The most rounds of work it pays for in the price of a plot.
    pub land_rounds: u16,
    /// How much of what a plot counts for in a standing it pays for, in
    /// percent.
    pub land_share: u16,
    /// How many credits from the best offer it stops walking and haggles.
    pub haggle: u16,
    /// How many credits short of a deal it stops when it doesn't want one.
    pub tease: u16,
    /// How many credits it then backs away.
    pub retreat: u16,
    /// Buys what it needs and sells the rest.
    pub steward: Weights,
    /// Buys up what is cheap and waits for a shortage.
    pub monopolist: Weights,
    /// Bids prices up and leaves others to pay them.
    pub agitator: Weights,
}

/// One temper: how much each choice appeals, and what a unit is worth to it
/// in percent of the market price.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Weights {
    /// How much of the clock passes before it buys what it needs, in percent.
    pub fill_after: u16,
    /// The appeal of buying more than it needs while units are cheap.
    pub hoard: u16,
    /// How many units beyond its need it hoards.
    pub hoard_units: u16,
    /// What a unit beyond its need is worth to it.
    pub spare_worth: u16,
    /// The appeal of selling, for each unit it can spare.
    pub sell: u16,
    /// What it asks for a spare unit as the auction opens.
    pub ask_first: u16,
    /// What it takes for one as the auction closes.
    pub ask_last: u16,
    /// The appeal of bidding a price up without meaning to pay it.
    pub provoke: u16,
    /// How far past a plot's worth it bids in the first half of a sale, in
    /// percent of that worth.
    pub overbid: u16,
    /// How much more a job counts for when it makes less of that good than it
    /// uses, in percent.
    pub needs: u16,
    /// How much more a job counts for when it already makes that good, in
    /// percent.
    pub focus: u16,
    /// Ticks it waits between offers.
    pub patience: NonZeroU16,
    /// The least the extra units of an overworked plot have to fetch for it to
    /// have a human work late, in credits, or `None` when it never does.
    pub overwork: Option<u16>,
    /// Whose plotters it puts a stop to.
    pub calms: Calms,
    /// Whether it incites a rival's human, once a turn.
    pub incites: bool,
}

/// Whose humans a bot stops from plotting, when it has the time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum Calms {
    /// It leaves them to it.
    Nobody,
    /// Those on its own plots.
    Own,
    /// Its own, and then everyone else's.
    Everyone,
}

/// The numbers the auctions run on. Prices, units and percentages are whole,
/// and times are in ticks.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MarketRules {
    /// Each good's own numbers, in the order of [`Good::ALL`].
    pub goods: [GoodRules; 4],
    /// What the store charges, in percent of the market price.
    pub store_sells: u16,
    /// The most units of a good the store takes from one trader in a round.
    pub store_limit: u16,
    /// How long traders have to choose a side.
    pub declare_ticks: u16,
    /// How long an auction runs while something happens.
    pub auction_ticks: u16,
    /// How many ticks the clock loses at once while nothing happens.
    pub idle_rush: u16,
    /// How long a line takes from the store's one price to the other.
    pub crossing_ticks: NonZeroU16,
    /// How long a unit takes to change hands.
    pub trade_ticks: u16,
    /// How long it takes once a deal has run for `quick_after` units.
    pub quick_trade_ticks: u16,
    /// Units a deal runs for before it speeds up.
    pub quick_after: u16,
    /// The sale of a plot.
    pub sale: SaleRules,
}

/// The numbers the sale of a plot runs on.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaleRules {
    /// One round in this many has a sale.
    pub one_in: u16,
    /// The first round that can have one.
    pub first_round: u32,
    /// The lowest bid, in credits.
    pub opening: u16,
    /// How many credits more the highest price in view is at first.
    pub span: u16,
    /// What a raise leaves on the clock at the least.
    pub last_call_ticks: u16,
    /// How many credits a bid has to rise by to do that.
    pub least_raise: u16,
}

/// One good's numbers.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GoodRules {
    /// The price before anyone is short of it.
    pub base: u16,
    /// The lowest the market price falls.
    pub cheapest: u16,
    /// The highest the market price and a bid climb.
    pub dearest: u16,
    /// Demand beyond what the traders need.
    pub spare_demand: u16,
    /// How far the price moves by itself in a round, either way. With 0 it
    /// follows demand and supply.
    pub swing: u16,
    /// Units each trader starts with.
    pub stock: u16,
    /// Units the store starts with.
    pub store: u16,
    /// What the store pays, in percent of the market price.
    pub store_buys: u16,
    /// Whether the buyer is off the world: it takes any number, and none of
    /// them come back.
    pub is_off_world: bool,
}

impl GoodRules {
    /// The price that follows `last`, halfway to what demand over supply makes
    /// of the base price, when the traders need `needs` units a round and there
    /// are `supply` of them.
    #[must_use]
    pub fn price_after(&self, last: i32, needs: i32, supply: i32) -> i32 {
        let demand = needs + i32::from(self.spare_demand);
        self.bounded(i32::midpoint(
            last,
            i32::from(self.base) * demand / supply.max(1),
        ))
    }

    /// The price, as near as the market lets it go.
    pub(in crate::sim) fn bounded(&self, price: i32) -> i32 {
        price.min(self.dearest.into()).max(self.cheapest.into())
    }
}

impl MarketRules {
    /// This good's own numbers.
    #[must_use]
    pub const fn good(&self, good: Good) -> &GoodRules {
        &self.goods[good as usize]
    }
}

impl Rules {
    /// The goods there are in this game, in the order they are sold.
    pub fn goods(&self) -> impl DoubleEndedIterator<Item = Good> {
        let is_there = |good: &Good| *good != Good::Nepeta || self.has_nepeta;
        Good::ALL.into_iter().filter(is_there)
    }

    /// Reads rules from RON text.
    ///
    /// # Errors
    ///
    /// Returns the parser's error, with its position, when the text is not
    /// RON, lacks a value, or names one the rules don't have.
    pub fn from_ron(text: &str) -> Result<Self, SpannedError> {
        ron::from_str(text)
    }

    /// The rules the game ships with, from `assets/rules.ron`.
    ///
    /// # Panics
    ///
    /// Panics if that file does not parse, which a test rules out.
    #[must_use]
    pub fn standard() -> Self {
        Self::from_ron(include_str!("../../assets/rules.ron"))
            .expect("assets/rules.ron parses, as its test checks")
    }
}
