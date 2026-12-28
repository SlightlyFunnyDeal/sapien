//! A trader's turn: the walk through the base and over the map, and what each
//! key does where the cat is.

use serde::{Deserialize, Serialize};

use super::beacon;
use super::colony::{Colony, Good, PlotId};
use super::dice::Dice;
use super::edge::Edge;
use super::event::{Event, count_down};
use super::incident::{Dealt, Incident};
use super::market::percent;
use super::port::{CORRIDOR_WAY, Doors, Room, stroll};
use super::rules::Rules;
use super::{
    Direction, Input, PLOT, Position, SUBPIXELS, SeatId, Secrets, TICKS_PER_SECOND, VIEW_WIDTH,
};

/// Where the cat on its turn is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Place {
    /// In the base.
    Port(Position),
    /// On the colony map.
    Map(Position),
}

/// The far end of the corridor.
const CORRIDOR_END: i32 = VIEW_WIDTH * SUBPIXELS;
/// How far from the base a cat comes out, and how far from the corridor's end
/// it goes in.
const STEP_OUT: i32 = 2 * SUBPIXELS;
/// How far down the base's row a cat that comes out stands.
const DOORSTEP: i32 = 12 * SUBPIXELS;

/// What a cat has with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Hands {
    /// Nothing.
    Empty,
    /// A human.
    Human {
        /// The job they are equipped for, if they are.
        job: Option<Good>,
        /// How often they have been upgraded.
        upgrades: u8,
        /// Whether they had soup as the round opened.
        had_soup: bool,
    },
    /// A survey to take of a plot.
    Survey,
}

impl Hands {
    /// A human who had no soup, with this job and so many upgrades.
    #[must_use]
    pub const fn human(job: Option<Good>, upgrades: u8) -> Self {
        Self::Human {
            job,
            upgrades,
            had_soup: false,
        }
    }
}

/// A turn's clock, in ticks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Clock {
    /// It starts with the trader's first key, or after this long.
    Waiting(u16),
    /// This much time is left.
    Running(u16),
}

impl Clock {
    /// The time left of `all`, which is all of it until the clock starts.
    #[must_use]
    pub const fn left(self, all: u16) -> u16 {
        match self {
            Self::Waiting(_) => all,
            Self::Running(left) => left,
        }
    }

    /// Whether it still waits for a first key. If not, it runs from now on.
    pub(in crate::sim) const fn waits(&mut self, has_key: bool, all: u16) -> bool {
        if let Self::Waiting(left) = *self {
            if left > 0 && !has_key {
                *self = Self::Waiting(left - 1);
                return true;
            }
            *self = Self::Running(all);
        }
        false
    }

    /// Takes a tick off, and returns what is left.
    pub(in crate::sim) fn run_down(&mut self, all: u16, events: &mut Vec<Event>) -> u16 {
        let before = self.left(all);
        let left = before.saturating_sub(1);
        *self = Self::Running(left);
        count_down(before, left, events);
        left
    }
}

/// Something a key does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Deed {
    /// Buy a human.
    Buy,
    /// Equip the human for a job.
    Equip(Good),
    /// Upgrade the human.
    Upgrade,
    /// Buy a survey.
    Survey,
    /// Go into the Milk Bar and end the turn.
    Drink,
    /// Place the human, changing it for the one there if there is one.
    Place,
    /// Take the human on this plot along.
    PickUp,
    /// Buy word of how likely an uprising is.
    Ask,
    /// Survey this plot.
    Read,
    /// Have the human on this plot work late.
    Overwork,
    /// See what the human on this plot is up to, and put a stop to it.
    Inspect {
        /// Whether they were plotting.
        was_plotting: bool,
    },
    /// Stir up a rival's human on this plot.
    Incite,
}

/// Why a key does nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Refusal {
    /// There is nothing here.
    Nothing,
    /// Someone has the plot, or it can't be had.
    Taken,
    /// The cat already has something with it.
    HandsFull,
    /// The Depot is empty.
    NoHumansLeft,
    /// It costs more than the trader has.
    TooDear,
    /// It takes more Alloy than the trader has.
    NoAlloy,
    /// What the room does is done to a human, and there is none.
    NoHuman,
    /// The human has no job yet.
    Unequipped,
    /// The human is under sand.
    Buried,
    /// The human has this job already or works late, or the plot was surveyed before.
    /// Or the trader has been told or has incited someone this turn.
    Done,
    /// The plot is not the trader's own.
    NotYours,
    /// The plot is the trader's own.
    Yours,
    /// Nobody works on the plot.
    NobodyHere,
    /// Nobody works late in the last round, as nothing would come of the Unrest.
    LastRound,
    /// The human has every upgrade already.
    Rebuilt,
}

/// Which of a trader's keys were pressed in a tick, beside the ones that walk.
#[derive(Debug, Default, Clone, Copy)]
pub(in crate::sim) struct Asked {
    pub act: bool,
    /// What is asked about the human under the cat. The last of a tick counts.
    pub tend: Option<Input>,
}

/// One trader's turn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Turn {
    /// Whose it is.
    pub seat: SeatId,
    /// Where their cat is.
    pub place: Place,
    /// What it has with it.
    pub hands: Hands,
    /// The time left.
    pub clock: Clock,
    /// How long the turn is.
    pub ticks: u16,
    /// What Space would do here, or why nothing.
    pub offer: Result<Deed, Refusal>,
    /// Whether they have stirred up a rival's human.
    pub has_incited: bool,
    /// What happened to the trader as it began, which only they are told.
    pub incident: Option<Incident>,
    /// Whether something bad would have happened, had they not been spared it. Only
    /// they are told.
    pub was_spared: bool,
    /// The Unrest as it began, in points, if the shared mind is theirs this round.
    /// Only they are told.
    pub mind: Option<i32>,
    /// Ticks they still have to read it, in which no key counts and the clock does
    /// not wait either.
    pub reading: u16,
}

/// What a turn needs beside its own state.
pub(in crate::sim) struct Around<'a> {
    pub colony: &'a mut Colony,
    pub secrets: &'a mut Secrets,
    pub rules: &'a Rules,
    /// Decides what the Milk Bar pays.
    pub dice: &'a mut Dice,
}

impl Turn {
    /// A turn for `seat`, its cat in the middle of the corridor.
    pub(in crate::sim) const fn new(seat: SeatId, colony: &Colony, rules: &Rules) -> Self {
        Self {
            seat,
            place: Place::Port(Position {
                x: CORRIDOR_END / 2,
                y: CORRIDOR_WAY,
            }),
            hands: Hands::Empty,
            clock: Clock::Waiting(rules.turn.wait_ticks),
            ticks: if colony.holding(seat).is_unfed {
                rules.turn.short_ticks
            } else {
                rules.turn.ticks
            },
            offer: Err(Refusal::Nothing),
            has_incited: false,
            incident: None,
            was_spared: false,
            mind: None,
            reading: 0,
        }
    }

    /// Settles what happened to the trader before their turn.
    pub(in crate::sim) fn begin_with(&mut self, dealt: Dealt, colony: &mut Colony) {
        match dealt {
            Dealt::Nothing => {}
            Dealt::Spared => self.was_spared = true,
            Dealt::Incident(incident) => {
                self.hands = incident.gain.settle(self.seat, colony);
                self.incident = Some(incident);
            }
        }
    }

    /// Lends the trader the shared mind for it: more time, and how much Unrest there
    /// is, in hundredths.
    pub(in crate::sim) fn lend_mind(&mut self, unrest: i32, edge: &Edge) {
        let ticks = percent(self.ticks.into(), edge.mind.map_or(100, |mind| mind.turn));
        self.ticks = ticks.min(u16::MAX.into()) as u16;
        self.mind = Some(unrest / 100);
    }

    /// Whether there is something for its trader alone to read before it.
    #[must_use]
    pub const fn has_news(&self) -> bool {
        self.incident.is_some() || self.was_spared || self.mind.is_some()
    }

    /// What an outfit for the human with them costs, in credits.
    ///
    /// # Panics
    ///
    /// Panics for a seat the game does not have.
    #[must_use]
    pub fn outfit_price(&self, colony: &Colony, rules: &Rules) -> i32 {
        let had_job = matches!(self.hands, Hands::Human { job: Some(_), .. });
        colony.outfit_price(self.seat, had_job, rules)
    }

    /// The time left, which is all of it until the clock starts.
    #[must_use]
    pub const fn left(&self) -> u16 {
        self.clock.left(self.ticks)
    }

    /// The plot their cat is on, or `None` in the base.
    #[must_use]
    pub fn plot(&self) -> Option<PlotId> {
        match self.place {
            Place::Map(at) => Some(PlotId::under(at)),
            Place::Port(_) => None,
        }
    }

    /// Plays one tick. `way` is where the trader walks, `heard` whether any
    /// key of theirs arrived, and `asked` what the others were for.
    /// Returns whether the turn is still on.
    pub(in crate::sim) fn step(
        &mut self,
        (way, heard, asked): (Option<Direction>, bool, Asked),
        around: &mut Around,
        events: &mut Vec<Event>,
    ) -> bool {
        if self.reading > 0 {
            self.reading -= 1;
            return true;
        }
        if self.clock.waits(way.is_some() || heard, self.ticks) {
            return true;
        }
        if let Some(way) = way {
            self.walk(way, around.colony, around.rules);
        }
        beacon::step((self.seat, self.plot()), around, events);
        self.offer = self.offer(around);
        if let Some(input) = asked.tend {
            self.answer(self.offer_to_tend(input, around), around, events);
        }
        if asked.act && self.offer == Ok(Deed::Drink) {
            self.drink(around, events);
            return false;
        }
        if asked.act {
            self.answer(self.offer, around, events);
        }
        let left = self.clock.run_down(self.ticks, events);
        if left == 0 {
            self.lose_human(events);
        }
        left > 0
    }

    /// Does what a key may do here, or says why not.
    fn answer(
        &mut self,
        offer: Result<Deed, Refusal>,
        around: &mut Around,
        events: &mut Vec<Event>,
    ) {
        let seat = self.seat;
        match offer {
            Ok(deed) => {
                let plot = self.plot();
                self.perform(deed, around);
                events.push(Event::Did { seat, deed, plot });
                self.offer = self.offer(around);
            }
            Err(refusal) => events.push(Event::Refused { seat, refusal }),
        }
    }

    /// Takes a step, out of the corridor at an open end and into it on the base's
    /// plot.
    pub(in crate::sim) fn walk(&mut self, way: Direction, colony: &Colony, rules: &Rules) {
        let speed = colony.walk_speed(self.seat, rules);
        let (port, doors) = (colony.port.middle(), Doors::of(colony.port));
        let half = PLOT * SUBPIXELS / 2;
        self.place = match self.place {
            Place::Port(at) => {
                let outside = |x| {
                    Place::Map(Position {
                        x,
                        y: port.y - half + DOORSTEP,
                    })
                };
                // Nothing but an open end of the corridor reaches the sides.
                match at.stepped(way, speed).x {
                    ..=0 => outside(port.x - half - STEP_OUT),
                    CORRIDOR_END.. => outside(port.x + half + STEP_OUT),
                    _ => Place::Port(stroll(at, way, (speed, rules), doors)),
                }
            }
            Place::Map(at) => {
                let at = at.stepped(way, speed).on_map();
                let inside = |x| Place::Port(Position { x, y: CORRIDOR_WAY });
                if PlotId::under(at) != colony.port {
                    Place::Map(at)
                } else if doors.leads_west(at.x < port.x) {
                    inside(STEP_OUT)
                } else {
                    inside(CORRIDOR_END - STEP_OUT)
                }
            }
        };
    }

    /// What Space would do where the cat is now.
    fn offer(&self, around: &Around) -> Result<Deed, Refusal> {
        match self.place {
            Place::Port(at) => self.offer_in(Room::at(at), around),
            Place::Map(at) => self.offer_on_plot(PlotId::under(at), around),
        }
    }

    fn offer_in(&self, room: Option<Room>, around: &Around) -> Result<Deed, Refusal> {
        let rules = &around.rules.turn;
        let holding = around.colony.holding(self.seat);
        let credits = holding.credits;
        let alloy = holding.stock[Good::Alloy as usize];
        let sells = |price: i32, deed| {
            if credits < price {
                return Err(Refusal::TooDear);
            }
            Ok(deed)
        };
        match (room.ok_or(Refusal::Nothing)?, self.hands) {
            (Room::MilkBar, _) => Ok(Deed::Drink),
            (Room::Outfitter(job), Hands::Human { job: has, .. }) if has == Some(job) => {
                Err(Refusal::Done)
            }
            (Room::Outfitter(job), Hands::Human { .. }) => sells(
                self.outfit_price(around.colony, around.rules),
                Deed::Equip(job),
            ),
            (Room::Vet, Hands::Human { upgrades, .. }) => match rules.next_visit(upgrades) {
                None => Err(Refusal::Rebuilt),
                Some(takes) if alloy < takes => Err(Refusal::NoAlloy),
                Some(_) => Ok(Deed::Upgrade),
            },
            (Room::Outfitter(_) | Room::Vet, _) => Err(Refusal::NoHuman),
            (Room::Depot | Room::Survey, Hands::Human { .. } | Hands::Survey) => {
                Err(Refusal::HandsFull)
            }
            (Room::Depot, Hands::Empty) if around.colony.depot == 0 => Err(Refusal::NoHumansLeft),
            (Room::Depot, Hands::Empty) => sells(around.colony.human_price, Deed::Buy),
            (Room::Survey, Hands::Empty) => sells(rules.survey_price.into(), Deed::Survey),
            (Room::Informant, _) if around.secrets.tip(self.seat).is_some() => Err(Refusal::Done),
            (Room::Informant, _) => sells(rules.tip_price.into(), Deed::Ask),
        }
    }

    /// Does what [`Self::offer`] allowed. Going for a drink ends the turn, so
    /// it is not done here.
    fn perform(&mut self, deed: Deed, around: &mut Around) {
        let rules = &around.rules.turn;
        let human_price = around.colony.human_price;
        let outfit_price = self.outfit_price(around.colony, around.rules);
        let mut pay = |price: i32| around.colony.holding_mut(self.seat).credits -= price;
        match deed {
            Deed::Buy => {
                pay(human_price);
                around.colony.depot -= 1;
                self.hands = Hands::human(None, 0);
            }
            Deed::Equip(job) => {
                pay(outfit_price);
                if let Hands::Human { job: has, .. } = &mut self.hands {
                    *has = Some(job);
                }
            }
            Deed::Upgrade => {
                if let Hands::Human { upgrades, .. } = &mut self.hands {
                    let stock = &mut around.colony.holding_mut(self.seat).stock;
                    stock[Good::Alloy as usize] -= rules.next_visit(*upgrades).unwrap_or(0);
                    *upgrades += 1;
                }
            }
            Deed::Survey => {
                pay(rules.survey_price.into());
                self.hands = Hands::Survey;
            }
            Deed::Place | Deed::PickUp | Deed::Read => self.work(around),
            Deed::Ask => {
                pay(rules.tip_price.into());
                around.secrets.ask(self.seat, &around.rules.uprising);
            }
            Deed::Overwork | Deed::Inspect { .. } | Deed::Incite => self.tend(deed, around),
            Deed::Drink => {}
        }
    }

    /// Ends the turn at the Milk Bar, which always pays something: the more
    /// time is left, the more it can be.
    fn drink(&mut self, around: &mut Around, events: &mut Vec<Event>) {
        let seconds = usize::from(self.left()) / TICKS_PER_SECOND as usize;
        let most = (seconds * usize::from(around.rules.turn.milk_bar)).max(1);
        let credits = 1 + around.dice.roll(most) as i32;
        around.colony.holding_mut(self.seat).credits += credits;
        let seat = self.seat;
        events.push(Event::Won { seat, credits });
        self.lose_human(events);
    }

    /// Lets go of a human who has no place when the turn ends.
    fn lose_human(&mut self, events: &mut Vec<Event>) {
        if let Hands::Human { .. } = std::mem::replace(&mut self.hands, Hands::Empty) {
            events.push(Event::Strayed(self.seat));
        }
    }
}
