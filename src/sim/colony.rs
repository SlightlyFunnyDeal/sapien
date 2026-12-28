//! The colony: what can be grown, and the plots it grows on.

use serde::{Deserialize, Serialize};

use super::happening::Happening;
use super::rules::{Rules, StandingRules};
use super::unrest::Mood;
use super::{COLUMNS, Cat, PLOT, Position, ROWS, SEATS, SUBPIXELS, SeatId, World, WorldId};

/// How many plots the colony has, the port's included.
pub const PLOTS: usize = (COLUMNS * ROWS) as usize;

/// Something a plot can make and traders can sell, in the order the auctions
/// go.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Good {
    /// What cats and humans eat.
    Rations,
    /// What most plots need to work.
    Power,
    /// What keeps the port's shuttles flying, and new humans coming.
    Alloy,
    /// A luxury, sold off the world.
    Nepeta,
}

impl Good {
    /// Every good, in order.
    pub const ALL: [Self; 4] = [Self::Rations, Self::Power, Self::Alloy, Self::Nepeta];

    /// What it is called.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Rations => "Rations",
            Self::Power => "Power",
            Self::Alloy => "Alloy",
            Self::Nepeta => "Nepeta",
        }
    }
}

/// What a plot's land is good for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Terrain {
    /// River land, best for Rations.
    Fertile,
    /// Open land, best for Power.
    Flat,
    /// Best for Alloy.
    Hills,
    /// A little of everything.
    Mixed,
}

impl Terrain {
    /// What it is called.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Fertile => "Fertile",
            Self::Flat => "Flat",
            Self::Hills => "Hills",
            Self::Mixed => "Mixed",
        }
    }
}

/// Which plot, counted from 0 along each row from the top left.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlotId(pub u8);

impl PlotId {
    /// Every plot, in order.
    pub fn all() -> impl DoubleEndedIterator<Item = Self> {
        (0..PLOTS as u8).map(Self)
    }

    /// The plot in this column and row.
    ///
    /// # Panics
    ///
    /// Panics for a place that is not on the map.
    #[must_use]
    pub const fn at(column: u8, row: u8) -> Self {
        assert!((column as i32) < COLUMNS && (row as i32) < ROWS);
        Self(row * COLUMNS as u8 + column)
    }

    /// Its column, from 0 at the left.
    #[must_use]
    pub const fn column(self) -> u8 {
        self.0 % COLUMNS as u8
    }

    /// Its row, from 0 at the top.
    #[must_use]
    pub const fn row(self) -> u8 {
        self.0 / COLUMNS as u8
    }

    /// The plot a point of the world view is on. A point outside is on the
    /// nearest plot.
    #[must_use]
    pub fn under(point: Position) -> Self {
        let along = |units: i32, most: i32| (units / (PLOT * SUBPIXELS)).clamp(0, most - 1) as u8;
        Self::at(along(point.x, COLUMNS), along(point.y, ROWS))
    }

    /// The plot next to it along each axis, where 0 stays and 1 is rightward or
    /// downward. At an edge of the map it stays.
    #[must_use]
    pub fn next(self, (x, y): (i32, i32)) -> Self {
        let along = |at: u8, by: i32, most: i32| (i32::from(at) + by).clamp(0, most - 1) as u8;
        Self::at(along(self.column(), x, COLUMNS), along(self.row(), y, ROWS))
    }

    /// How many plots it is to `other`, where a diagonal step is one.
    #[must_use]
    pub fn steps_to(self, other: Self) -> u8 {
        let across = self.column().abs_diff(other.column());
        across.max(self.row().abs_diff(other.row()))
    }

    /// The middle of the plot.
    #[must_use]
    pub const fn middle(self) -> Position {
        const SIDE: i32 = PLOT * SUBPIXELS;
        Position {
            x: self.column() as i32 * SIDE + SIDE / 2,
            y: self.row() as i32 * SIDE + SIDE / 2,
        }
    }
}

/// One plot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plot {
    /// What the land is good for, or `None` under the port.
    pub terrain: Option<Terrain>,
    /// Whose it is.
    pub owner: Option<SeatId>,
    /// The human placed here, if one is.
    pub human: Option<Worker>,
    /// Units it has been seen to make since production last began.
    pub produced: u8,
    /// How rich its Nepeta is, in the view of a trader who surveyed it.
    pub richness: Option<u8>,
}

/// A human at work on a plot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Worker {
    /// What they make.
    pub job: Good,
    /// How often The Vet has upgraded them.
    pub upgrades: u8,
    /// Whether they work late this round.
    pub is_overworked: bool,
    /// Whether they are up to something. A view has it as far as whispers carry.
    pub plotting: Plotting,
    /// Whether they are under sand, and make nothing until they are fetched and
    /// have a new outfit.
    pub is_buried: bool,
    /// Whether they had soup as the round opened: they plot only for a rival, and stay
    /// when the others rise.
    pub had_soup: bool,
}

/// Whether a human plots.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Plotting {
    /// They work and idle.
    No,
    /// By themselves, until someone inspects them or a round begins calm.
    Yes,
    /// A rival stirred them up. They go on until someone inspects them, and leave
    /// first when the humans rise.
    Incited,
}

impl Worker {
    /// A human new to this job, who has not been upgraded.
    #[must_use]
    pub const fn new(job: Good) -> Self {
        Self {
            job,
            upgrades: 0,
            is_overworked: false,
            plotting: Plotting::No,
            is_buried: false,
            had_soup: false,
        }
    }
}

impl Plot {
    /// The job of the human placed here, if one is.
    #[must_use]
    pub fn job(&self) -> Option<Good> {
        self.human.map(|human| human.job)
    }

    /// Whether the human here is under sand.
    #[must_use]
    pub fn is_buried(&self) -> bool {
        self.human.is_some_and(|human| human.is_buried)
    }

    /// The job of the human here, unless they are under sand.
    #[must_use]
    pub fn makes(&self) -> Option<Good> {
        self.job().filter(|_| !self.is_buried())
    }

    /// Whether a human works late here this round.
    #[must_use]
    pub fn is_overworked(&self) -> bool {
        self.human.is_some_and(|human| human.is_overworked)
    }

    /// Whether a human here is up to something.
    #[must_use]
    pub fn is_plotting(&self) -> bool {
        self.human
            .is_some_and(|human| human.plotting != Plotting::No)
    }

    /// Whether a rival has stirred up the human here.
    #[must_use]
    pub fn is_incited(&self) -> bool {
        self.human
            .is_some_and(|human| human.plotting == Plotting::Incited)
    }

    /// Whether anyone can still claim it.
    #[must_use]
    pub const fn is_free(&self) -> bool {
        self.terrain.is_some() && self.owner.is_none()
    }
}

/// What one trader has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Holdings {
    /// Money in hand.
    pub credits: i32,
    /// Units in hand, by good.
    pub stock: [i32; 4],
    /// What it all came to when standings were last counted.
    pub standing: i32,
    /// Whether the cat went without its meal, which makes its next turn
    /// short.
    pub is_unfed: bool,
}

/// What a trader's standing is made of, in credits.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Worth {
    /// Money in hand.
    pub credits: i32,
    /// What their plots count for.
    pub land: i32,
    /// Their goods at the market price.
    pub goods: i32,
    /// What their placed humans count for.
    pub humans: i32,
}

impl Worth {
    /// The standing.
    #[must_use]
    pub const fn total(self) -> i32 {
        self.credits + self.land + self.goods + self.humans
    }
}

/// Everything about the game that all four traders can see.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Colony {
    /// The world it is on.
    pub world: WorldId,
    /// Which round it is, from 1. Before the first it is 0.
    pub round: u32,
    /// The order of turns this round, the lowest standing first. A plot two
    /// traders claim at once goes to whoever is earlier in it.
    pub order: [SeatId; SEATS],
    /// The plot the port stands on.
    pub port: PlotId,
    /// Every plot, each at its [`PlotId`]'s number.
    pub plots: Vec<Plot>,
    /// Every trader's cat, by seat.
    pub cats: [Cat; SEATS],
    /// What each trader has, by seat.
    pub holdings: [Holdings; SEATS],
    /// The seat that comes first of two that are level: the game's first one, however
    /// the seats are counted.
    pub(in crate::sim) first: SeatId,
    /// The market price of each good, in credits.
    pub prices: [i32; 4],
    /// Units of each good in the port's store.
    pub store: [i32; 4],
    /// Humans waiting in the Depot.
    pub depot: i32,
    /// What one of them costs, in credits: in this round's turns, and once they
    /// are over, or an uprising takes their place, in the next one's.
    pub human_price: i32,
    /// How the humans took things as this round's turns began.
    pub mood: Mood,
    /// What has happened to the colony this round, once its turns are over.
    pub happening: Option<Happening>,
    /// The plot with a salvage beacon on it, until a cat gets there or the turns
    /// are over.
    pub beacon: Option<PlotId>,
}

impl Colony {
    /// The place in the order of the turns after that of `seat`.
    pub(in crate::sim) fn place_after(&self, seat: SeatId) -> usize {
        let at = self.order.iter().position(|it| *it == seat);
        at.map_or(SEATS, |at| at + 1)
    }

    /// The colony as these cats find it, on these plots of a world.
    pub(in crate::sim) fn new(
        (world, plots): (&World, Vec<Plot>),
        cats: [Cat; SEATS],
        rules: &Rules,
    ) -> Self {
        let goods = &rules.market.goods;
        let mut colony = Self {
            world: world.id,
            round: 0,
            order: SeatId::ALL,
            port: world.port(),
            plots,
            cats,
            holdings: cats.map(|cat| Holdings {
                credits: (i32::from(rules.credits) + i32::from(rules.edge(cat.race).purse)).max(0),
                stock: goods.each_ref().map(|good| good.stock.into()),
                standing: 0,
                is_unfed: false,
            }),
            first: SeatId::FIRST,
            prices: goods.each_ref().map(|good| good.base.into()),
            store: goods.each_ref().map(|good| good.store.into()),
            depot: rules.turn.depot.into(),
            human_price: rules.turn.human_price.into(),
            mood: Mood::default(),
            happening: None,
            beacon: None,
        };
        colony.count_standings(rules);
        colony
    }

    /// This plot.
    ///
    /// # Panics
    ///
    /// Panics for a plot that is not on the map.
    #[must_use]
    pub fn plot(&self, plot: PlotId) -> &Plot {
        &self.plots[usize::from(plot.0)]
    }

    pub(in crate::sim) fn plot_mut(&mut self, plot: PlotId) -> &mut Plot {
        &mut self.plots[usize::from(plot.0)]
    }

    /// Every human at work.
    pub(in crate::sim) fn humans_mut(&mut self) -> impl Iterator<Item = &mut Worker> {
        self.plots.iter_mut().filter_map(|plot| plot.human.as_mut())
    }

    /// What the trader in `seat` has.
    ///
    /// # Panics
    ///
    /// Panics for a seat the game does not have.
    #[must_use]
    pub const fn holding(&self, seat: SeatId) -> &Holdings {
        &self.holdings[seat.0 as usize]
    }

    pub(in crate::sim) const fn holding_mut(&mut self, seat: SeatId) -> &mut Holdings {
        &mut self.holdings[seat.0 as usize]
    }

    /// The humans `seat` has placed, in the order of their plots.
    pub fn humans(&self, seat: SeatId) -> impl Iterator<Item = Worker> {
        let is_theirs = move |plot: &&Plot| plot.owner == Some(seat);
        self.plots
            .iter()
            .filter(is_theirs)
            .filter_map(|plot| plot.human)
    }

    /// Their jobs.
    pub fn jobs(&self, seat: SeatId) -> impl Iterator<Item = Good> {
        self.humans(seat).map(|human| human.job)
    }

    /// How many plots `seat` owns.
    #[must_use]
    pub fn land(&self, seat: SeatId) -> usize {
        let is_theirs = |plot: &&Plot| plot.owner == Some(seat);
        self.plots.iter().filter(is_theirs).count()
    }

    /// Units of `good` that `seat` has a use for next round: its upkeep, Alloy for
    /// The Vet and Nepeta for soup. The market counts this as demand.
    #[must_use]
    pub fn demand(&self, seat: SeatId, good: Good, rules: &Rules) -> i32 {
        match good {
            Good::Rations | Good::Power => self.need(seat, good, &rules.production),
            Good::Alloy => self.vet_alloy(seat, rules),
            Good::Nepeta => self.soup(seat, rules),
        }
    }

    /// Units of `good` that all traders have a use for next round.
    #[must_use]
    pub fn demands(&self, good: Good, rules: &Rules) -> i32 {
        let demands = SeatId::ALL.map(|seat| self.demand(seat, good, rules));
        demands.iter().sum()
    }

    /// Units of `good` that all traders have.
    #[must_use]
    pub fn in_hand(&self, good: Good) -> i32 {
        let holdings = self.holdings.iter();
        holdings.map(|holding| holding.stock[good as usize]).sum()
    }

    /// What everything `seat` has counts for as things stand.
    ///
    /// # Panics
    ///
    /// Panics for a seat the game does not have.
    #[must_use]
    pub fn worth(&self, seat: SeatId, rules: &StandingRules) -> Worth {
        let holding = self.holding(seat);
        let goods = holding.stock.iter().zip(self.prices);
        let humans = self.humans(seat);
        Worth {
            credits: holding.credits,
            land: self.land(seat) as i32 * i32::from(rules.plot),
            goods: goods.map(|(units, price)| units * price).sum(),
            humans: humans.map(|human| rules.worker(human.upgrades)).sum(),
        }
    }

    /// Everyone, the highest standing first as they were last counted. Of two
    /// that are level, the one in the game's lower seat comes first.
    #[must_use]
    pub fn ranking(&self) -> [SeatId; SEATS] {
        self.ranked(self.holdings.map(|holding| holding.standing))
    }

    /// Everyone, whoever came to the most of these first, and ties as above.
    pub(in crate::sim) fn ranked(&self, all: [i32; SEATS]) -> [SeatId; SEATS] {
        let mut seats = SeatId::ALL;
        seats.sort_by_key(|seat| {
            let place = seat.counted_from(self.first).0;
            (-all[usize::from(seat.0)], place)
        });
        seats
    }

    /// Writes down everyone's standing.
    pub(in crate::sim) fn count_standings(&mut self, rules: &Rules) {
        for seat in SeatId::ALL {
            self.holding_mut(seat).standing = self.worth(seat, &rules.standings).total();
        }
    }
}
