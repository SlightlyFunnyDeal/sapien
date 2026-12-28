//! The Uprising: half of the humans leave their plots, and instead of taking
//! turns the traders hunt them, one after another. Each hunt has its own share
//! of them, who run for the sides of the map.

use serde::{Deserialize, Serialize};

use super::colony::{Colony, Good, Plot, PlotId, Worker};
use super::dice::{Dice, MILLE};
use super::event::Event;
use super::market::percent;
use super::rules::{Rules, UprisingRules};
use super::standings::Readers;
use super::turn::Clock;
use super::walk::{Position, VIEW_WIDTH};
use super::{COLUMNS, Direction, ROWS, SEATS, SUBPIXELS, SeatId};

/// The humans have risen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Uprising {
    /// What is going on.
    pub stage: UprisingStage,
    /// Every human who is still loose.
    pub loose: Vec<Loose>,
    /// How each trader has done so far, by seat.
    pub hauls: [Haul; SEATS],
}

/// A part of an uprising.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UprisingStage {
    /// The humans leave their plots, for this many ticks more.
    Outbreak(u16),
    /// A trader hunts.
    Hunt(Hunt),
    /// The last hunt is over, and nothing moves for this many ticks more.
    Dust(u16),
    /// Everyone reads what came of it.
    Report {
        /// Ticks left to read it in, which only go by while several people do.
        left: u16,
    },
}

/// One trader's hunt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hunt {
    /// Whose it is.
    pub seat: SeatId,
    /// Where their cat is, on the map.
    pub at: Position,
    /// The time left.
    pub clock: Clock,
    /// Ticks until the cat is on its feet again after a pounce.
    pub rest: u16,
}

/// A human who has left their plot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Loose {
    /// The plot they left.
    pub from: PlotId,
    /// Whose human they were.
    pub owner: SeatId,
    /// What they were at work.
    pub worker: Worker,
    /// Whose hunt they run in.
    pub hunter: SeatId,
    /// Where they are.
    pub at: Position,
    /// Which side of the map they make for, or `None` until they set out.
    pub way: Option<Direction>,
}

/// What an uprising brought and cost one trader.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Haul {
    /// Humans they caught, whoever owned them.
    pub caught: u8,
    /// The Rations that made.
    pub rations: i32,
    /// What those of theirs who got away took along, in units of each good.
    pub taken: [i32; 4],
}

/// How likely an uprising is, as the Informant puts it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Odds {
    /// It can't happen.
    None,
    /// It would be a surprise.
    Slim,
    /// It would not.
    Fair,
    /// Nobody would bet against it.
    High,
    /// It is as good as here.
    Certain,
}

/// How far under the middle of its plot a human steps off it, and how far under
/// the middle plot's a hunt starts: in front of a base there.
const STEP_OFF: i32 = 4 * SUBPIXELS;
const DOORSTEP: i32 = 13 * SUBPIXELS;
/// The plot in the middle of the map. A cat that starts from an edge can't reach
/// whoever runs for the other.
const MIDDLE: PlotId = PlotId::at(COLUMNS as u8 / 2, ROWS as u8 / 2);

/// A place this far below the middle of a plot.
fn below(plot: PlotId, down: i32) -> Position {
    let at = plot.middle();
    Position {
        y: at.y + down,
        ..at
    }
}

impl UprisingRules {
    /// How likely an uprising is with this much Unrest, in per mille.
    pub(in crate::sim) fn chance(&self, unrest: i32) -> i32 {
        let chance = (unrest - self.from) * i32::from(self.per_point) / 100;
        chance.clamp(0, MILLE)
    }

    /// What the Informant calls the chance this much Unrest makes.
    pub(in crate::sim) fn odds(&self, unrest: i32) -> Odds {
        let (slim, fair) = self.odds;
        match self.chance(unrest) {
            0 => Odds::None,
            MILLE => Odds::Certain,
            chance if chance <= slim => Odds::Slim,
            chance if chance <= fair => Odds::Fair,
            _ => Odds::High,
        }
    }

    /// How many of so many humans at work leave.
    #[must_use]
    pub fn leavers(&self, at_work: usize) -> usize {
        at_work * usize::from(self.share) / 100
    }

    /// What a human costs in the round after one, when they usually cost `usual`.
    #[must_use]
    pub fn dearer(&self, usual: u16) -> i32 {
        percent(usual.into(), self.price)
    }
}

/// Who leaves when the humans rise: a share of all at work who had no soup, the incited
/// first, then those who work late, and then whoever chance has.
fn rising(colony: &Colony, rules: &UprisingRules, dice: &mut Dice) -> Vec<(PlotId, Plot)> {
    let at_work = PlotId::all().map(|id| (id, *colony.plot(id)));
    let is_restless = |plot: &Plot| plot.human.is_some_and(|human| !human.had_soup);
    let mut all: Vec<_> = at_work.filter(|(_, plot)| is_restless(plot)).collect();
    dice.shuffle(&mut all);
    // The sort keeps equals in their shuffled order.
    all.sort_by_key(|(_, plot)| (!plot.is_incited(), !plot.is_overworked()));
    all.truncate(rules.leavers(all.len()));
    all
}

impl Hunt {
    /// Moves the cat on by a tick, and returns whether it is on its feet: it takes a
    /// while to get up after a miss.
    pub(in crate::sim) fn walk(&mut self, way: Option<Direction>, rules: &UprisingRules) -> bool {
        if self.rest > 0 {
            self.rest -= 1;
            return false;
        }
        if let Some(way) = way {
            self.at = self.at.stepped(way, rules.hunt_speed).on_map();
        }
        true
    }
}

impl Uprising {
    /// Has the humans rise and leave their plots, each to run in one of the
    /// traders' hunts. `None` when there are too few of them.
    pub(in crate::sim) fn new(
        colony: &mut Colony,
        rules: &UprisingRules,
        dice: &mut Dice,
    ) -> Option<Self> {
        let mut rising = rising(colony, rules, dice);
        dice.shuffle(&mut rising);
        let hunters = colony.order.into_iter().cycle();
        let loose: Vec<_> = rising
            .into_iter()
            .zip(hunters)
            .filter_map(|((from, plot), hunter)| {
                Some(Loose {
                    from,
                    owner: plot.owner?,
                    worker: plot.human?,
                    hunter,
                    at: below(from, STEP_OFF),
                    way: None,
                })
            })
            .collect();
        for human in &loose {
            let plot = colony.plot_mut(human.from);
            (plot.human, plot.produced) = (None, 0);
        }
        (!loose.is_empty()).then(|| Self {
            stage: UprisingStage::Outbreak(rules.outbreak_ticks),
            loose,
            hauls: [Haul::default(); SEATS],
        })
    }

    /// Whose hunt is on, if one is.
    #[must_use]
    pub const fn hunter(&self) -> Option<SeatId> {
        match self.stage {
            UprisingStage::Hunt(hunt) => Some(hunt.seat),
            _ => None,
        }
    }

    /// Those who run in the hunt of `seat`.
    pub fn quarry(&self, seat: SeatId) -> impl Iterator<Item = &Loose> {
        self.loose.iter().filter(move |human| human.hunter == seat)
    }

    /// Plays one tick, and returns whether it is still on. `walking` is where
    /// each trader walks, `heard` whose keys arrived and `acted` who pressed
    /// Space. The report waits for `readers`.
    pub(in crate::sim) fn step(
        &mut self,
        (walking, heard, acted): ([Option<Direction>; SEATS], [bool; SEATS], [bool; SEATS]),
        (colony, rules, dice): (&mut Colony, &Rules, &mut Dice),
        readers: Readers,
        events: &mut Vec<Event>,
    ) -> bool {
        match &mut self.stage {
            UprisingStage::Outbreak(left) | UprisingStage::Dust(left) if *left > 1 => *left -= 1,
            UprisingStage::Outbreak(_) => self.stage = self.next_hunt(0, colony, rules),
            UprisingStage::Dust(_) => {
                let left = rules.standings.read_ticks;
                self.stage = UprisingStage::Report { left };
            }
            UprisingStage::Report { left } => return readers.read(left),
            UprisingStage::Hunt(hunt) => {
                let mut hunt = *hunt;
                let seat = usize::from(hunt.seat.0);
                let keys = (walking[seat], heard[seat], acted[seat]);
                let is_on = self.hunt(&mut hunt, keys, (colony, rules, dice), events);
                self.stage = if is_on {
                    UprisingStage::Hunt(hunt)
                } else {
                    self.next_hunt(colony.place_after(hunt.seat), colony, rules)
                };
            }
        }
        true
    }

    /// The first hunt from `place` in the order on that has anyone to hunt.
    fn next_hunt(&self, place: usize, colony: &Colony, rules: &Rules) -> UprisingStage {
        let mut left = colony.order.into_iter().skip(place);
        let next = left.find(|seat| self.quarry(*seat).next().is_some());
        next.map_or(UprisingStage::Dust(rules.uprising.dust_ticks), |seat| {
            UprisingStage::Hunt(Hunt {
                seat,
                at: below(MIDDLE, DOORSTEP),
                clock: Clock::Waiting(rules.turn.wait_ticks),
                rest: 0,
            })
        })
    }

    /// Plays one tick of a hunt, and returns whether it goes on: until its time
    /// is up, when whoever is left has got away, or nobody is.
    fn hunt(
        &mut self,
        hunt: &mut Hunt,
        (way, heard, acted): (Option<Direction>, bool, bool),
        (colony, rules, dice): (&mut Colony, &Rules, &mut Dice),
        events: &mut Vec<Event>,
    ) -> bool {
        let rules = &rules.uprising;
        if hunt.clock.waits(way.is_some() || heard, rules.hunt_ticks) {
            return true;
        }
        if hunt.walk(way, rules) && acted {
            self.pounce(hunt, colony, rules, events);
        }
        for human in &mut self.loose {
            if human.hunter == hunt.seat {
                human.run(hunt.at, rules, dice);
            }
        }
        let left = hunt.clock.run_down(rules.hunt_ticks, events);
        self.lose(hunt.seat, left == 0, (colony, rules), events);
        self.quarry(hunt.seat).next().is_some()
    }

    /// Takes the nearest human within reach, or lands on nothing and needs
    /// longer to get up.
    fn pounce(
        &mut self,
        hunt: &mut Hunt,
        colony: &mut Colony,
        rules: &UprisingRules,
        events: &mut Vec<Event>,
    ) {
        let seat = hunt.seat;
        let humans = self.loose.iter().enumerate();
        let in_reach = humans
            .filter(|(_, human)| human.hunter == seat && human.at.is_within(hunt.at, rules.reach))
            .min_by_key(|(_, human)| human.at.away(hunt.at));
        let Some((index, _)) = in_reach else {
            hunt.rest = rules.miss_ticks;
            events.push(Event::Missed { seat, at: hunt.at });
            return;
        };
        let human = self.loose.remove(index);
        hunt.rest = rules.catch_ticks;
        hunt.at = human.at.on_map();
        let rations = i32::from(rules.rations);
        colony.holding_mut(seat).stock[Good::Rations as usize] += rations;
        let haul = &mut self.hauls[usize::from(seat.0)];
        haul.caught += 1;
        haul.rations += rations;
        let at = human.at;
        events.push(Event::Caught { seat, at });
    }

    /// Lets go of those in the hunt of `seat` who are off the map, or of all of
    /// them, with what they can carry from their owner's largest stock.
    fn lose(
        &mut self,
        seat: SeatId,
        all: bool,
        (colony, rules): (&mut Colony, &UprisingRules),
        events: &mut Vec<Event>,
    ) {
        let is_gone = |human: &mut Loose| {
            let is_off = !(0..VIEW_WIDTH * SUBPIXELS).contains(&human.at.x);
            human.hunter == seat && (all || is_off)
        };
        for human in self.loose.extract_if(.., is_gone) {
            let owner = human.owner;
            let stock = &mut colony.holding_mut(owner).stock;
            // The last of equals would win, so look from the end.
            let goods = Good::ALL.into_iter().rev();
            let good = goods.max_by_key(|good| stock[*good as usize]);
            let good = good.unwrap_or(Good::Rations);
            let units = stock[good as usize].min(rules.loot.into());
            stock[good as usize] -= units;
            let haul = &mut self.hauls[usize::from(owner.0)];
            haul.taken[good as usize] += units;
            events.push(Event::Escaped {
                owner,
                hunter: seat,
                good,
                units,
            });
        }
    }
}

impl Loose {
    /// Sets out sooner or later, and then runs for one side of the map, round
    /// a `cat` that comes close.
    fn run(&mut self, cat: Position, rules: &UprisingRules, dice: &mut Dice) {
        let Some(way) = self.way else {
            if dice.roll(rules.dawdle.into()) == 0 {
                self.way = dice.pick(&[Direction::West, Direction::East]);
            }
            return;
        };
        let step = |way| {
            let to = self.at.stepped(way, rules.run_speed);
            // The sides are the way out, and the top and the foot are not.
            let y = to.on_map().y;
            Position { y, ..to }
        };
        self.at = if self.at.is_within(cat, rules.scare) {
            let (x, _) = way.axes();
            let round = [(x, 0), (x, -1), (x, 1), (0, -1), (0, 1)];
            let ways = round.into_iter().rev();
            let ways = ways.filter_map(|(x, y)| Direction::from_axes(x, y));
            ways.map(step)
                .max_by_key(|to| to.away(cat))
                .unwrap_or(self.at)
        } else {
            step(way)
        };
    }
}
