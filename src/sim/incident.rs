//! What happens to one trader, now and then, as their turn begins. Nobody else
//! hears of it.

use serde::{Deserialize, Serialize};

use super::SeatId;
use super::colony::{Colony, Good};
use super::dice::Dice;
use super::rules::Rules;
use super::turn::Hands;

/// The numbers the traders' own events run on.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IncidentRules {
    /// How likely a turn is to start with one, in per mille.
    pub chance: u16,
    /// How long a person has to read it before their keys count.
    pub read_ticks: u16,
    /// The ones that bring something, each at most once a game.
    pub good: Vec<Incident>,
    /// The ones that cost something, each at most once a game.
    pub bad: Vec<Incident>,
}

/// Something that happens to a trader, and what it changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Incident {
    /// What happened.
    pub cause: Cause,
    /// What it brings or costs.
    pub gain: Gain,
}

/// What can happen to a trader.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Cause {
    /// An old shipping claim was settled.
    Claim,
    /// An auditor found them asleep on the accounts.
    Audit,
    /// They stared at a clerk.
    Stare,
    /// They sat in a crate.
    Crate,
    /// They slept in the sun.
    Sunbeam,
    /// They heard a tin being opened.
    Tin,
    /// A human followed them home.
    Follower,
    /// They nudged a satellite.
    Satellite,
    /// A vase stood near the edge.
    Vase,
    /// They wanted out, and then didn't.
    Airlock,
    /// They sat on a console.
    Console,
    /// They ran about at three in the morning.
    Gallop,
    /// They tasted the Rations.
    Tasting,
    /// They slept on a converter.
    Converter,
}

/// What an incident changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Gain {
    /// Credits, or a bill when below 0.
    Credits(i16),
    /// Units of a good, or a loss when below 0.
    Goods(Good, i8),
    /// A human equipped for a job, who comes along.
    Human(Good),
}

/// What a turn starts with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::sim) enum Dealt {
    Nothing,
    /// A bad one was due, for someone they never happen to.
    Spared,
    Incident(Incident),
}

/// The incidents still to come in a game, the next one last.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(in crate::sim) struct Incidents {
    pub good: Vec<Incident>,
    pub bad: Vec<Incident>,
}

impl Incidents {
    pub fn new(rules: &IncidentRules, dice: &mut Dice) -> Self {
        let mut shuffled = |incidents: &[Incident]| {
            let mut incidents = incidents.to_vec();
            dice.shuffle(&mut incidents);
            incidents
        };
        Self {
            good: shuffled(&rules.good),
            bad: shuffled(&rules.bad),
        }
    }

    /// What the turn of `seat` starts with, if anything. The leader only has bad
    /// ones and last place only good ones, and none asks for more than they have. One
    /// that a trader is spared stays for someone else.
    pub fn deal(
        &mut self,
        seat: SeatId,
        colony: &Colony,
        (rules, dice): (&Rules, &mut Dice),
    ) -> Dealt {
        // Both are rolled every turn, so one without leaves the later ones as they
        // were.
        let (is_due, is_lucky) = (
            dice.happens(rules.incidents.chance.into()),
            dice.roll(2) == 0,
        );
        let (last, leader) = (colony.order[0], colony.order[colony.order.len() - 1]);
        let is_good = seat == last || (seat != leader && is_lucky);
        let deck = if is_good {
            &mut self.good
        } else {
            &mut self.bad
        };
        let next = deck.iter().rposition(|it| it.gain.suits(seat, colony));
        match next.filter(|_| is_due) {
            None => Dealt::Nothing,
            Some(_) if !is_good && colony.edge(seat, rules).is_spared => Dealt::Spared,
            Some(next) => Dealt::Incident(deck.remove(next)),
        }
    }
}

impl Gain {
    /// Whether it leaves a trader with more than before.
    #[must_use]
    pub const fn is_good(self) -> bool {
        match self {
            Self::Credits(credits) => credits > 0,
            Self::Goods(_, units) => units > 0,
            Self::Human(_) => true,
        }
    }

    /// Whether `seat` can pay it, or has a use for it.
    fn suits(self, seat: SeatId, colony: &Colony) -> bool {
        let holding = colony.holding(seat);
        match self {
            Self::Credits(credits) => holding.credits + i32::from(credits) >= 0,
            Self::Goods(good, units) => holding.stock[good as usize] + i32::from(units) >= 0,
            Self::Human(_) => colony.jobs(seat).count() < colony.land(seat),
        }
    }

    /// Settles it with `seat`, and returns what their cat has with it then.
    pub(in crate::sim) fn settle(self, seat: SeatId, colony: &mut Colony) -> Hands {
        let holding = colony.holding_mut(seat);
        match self {
            Self::Credits(credits) => holding.credits += i32::from(credits),
            Self::Goods(good, units) => holding.stock[good as usize] += i32::from(units),
            Self::Human(job) => {
                return Hands::human(Some(job), 0);
            }
        }
        Hands::Empty
    }
}
