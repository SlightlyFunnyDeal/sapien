//! The bots. A bot sees the [`View`] its seat would and answers with the
//! [`Input`] a player would press, so it can't cheat.
//!
//! In an auction it has two halves: `worth` decides what to do, by scoring a
//! few choices, and `trees` does it, one step at a time. `land` values plots
//! and races for them, `errand` is its turn, and `hunt` its part in an uprising.

mod errand;
mod hunt;
mod land;
#[cfg(test)]
mod tests;
mod trees;
mod walk;
mod worth;

use bonsai_bt::{BT, UpdateArgs};
use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::{Rng, SeedableRng};
use serde::{Deserialize, Serialize};

use crate::sim::{
    Colony, Direction, Input, Lot, Market, Phase, PlotId, Rules, SeatId, UprisingStage, View,
    Weights, World, WorldId,
};
use hunt::Chase;
use land::{Eye, Race};
use trees::{Act, Board, Scene};
use worth::{Choice, Sight};

/// What drives a bot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Temper {
    /// Buys what it needs and sells the rest.
    Steward,
    /// Buys up what is cheap and waits for a shortage.
    Monopolist,
    /// Bids prices up and leaves others to pay them.
    Agitator,
}

impl Temper {
    /// Each of them.
    pub const ALL: [Self; 3] = [Self::Steward, Self::Monopolist, Self::Agitator];

    /// What the others call it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Steward => "Steward",
            Self::Monopolist => "Monopolist",
            Self::Agitator => "Agitator",
        }
    }

    /// How one of this temper in `seat` looks at land.
    const fn eye<'a>(self, seat: SeatId, colony: &'a Colony, rules: &'a Rules) -> Eye<'a> {
        Eye {
            seat,
            colony,
            rules,
            weights: self.weights(rules),
            stirred: &[],
        }
    }

    const fn weights(self, rules: &Rules) -> Weights {
        match self {
            Self::Steward => rules.bots.steward,
            Self::Monopolist => rules.bots.monopolist,
            Self::Agitator => rules.bots.agitator,
        }
    }
}

/// As high as a bot bids that doesn't mean it: past any price, so only the
/// best ask stops it. A seller who is quick can still make it pay.
const BLUFF: i32 = i32::MAX / 2;

/// One bot in one seat.
#[derive(Debug, Clone)]
pub struct Bot {
    seat: SeatId,
    temper: Temper,
    /// The rules without what a world changes, and as they are on the one it knows, which
    /// it learns when it first sees it.
    given: Rules,
    rules: Rules,
    world: Option<WorldId>,
    dice: ChaCha8Rng,
    /// What it thinks a price is in this auction, in percent of what it is.
    whim: i32,
    /// What it last saw auctioned.
    lot: Option<Lot>,
    /// What it last saw and chose in this auction, and the tick it looks
    /// again.
    seen: Option<(Choice, Sight)>,
    look_at: u64,
    tree: BT<Act, Board>,
    /// Its land rush, while one is on.
    race: Option<Race>,
    /// Its hunt, while one is on.
    chase: Option<Chase>,
    /// Whom it found incited on its turn, while that is on.
    stirred: Vec<PlotId>,
}

impl Bot {
    /// A bot of this temper in `seat`, where `given` are the rules without what a world
    /// changes. The seed decides its whims.
    #[must_use]
    pub fn new(temper: Temper, seat: SeatId, given: &Rules, seed: u64) -> Self {
        let mut dice = ChaCha8Rng::seed_from_u64(seed);
        // The rules use the first few streams.
        dice.set_stream(16 + u64::from(seat.0));
        Self {
            seat,
            temper,
            given: given.clone(),
            rules: given.clone(),
            world: None,
            dice,
            whim: 100,
            lot: None,
            seen: None,
            look_at: 0,
            tree: trees::tree(Choice::Rest, 1, given),
            race: None,
            chase: None,
            stirred: Vec::new(),
        }
    }

    /// Where it sits.
    #[must_use]
    pub const fn seat(&self) -> SeatId {
        self.seat
    }

    /// Plays by `given` from now on, such as another difficulty's, as they are on whatever
    /// world it is on.
    pub fn retrain(&mut self, given: &Rules) {
        (self.given, self.world) = (given.clone(), None);
    }

    /// Learns how the rules are on this world, unless it knows.
    fn learn(&mut self, world: WorldId) {
        if self.world != Some(world) {
            self.rules = self.given.on(&World::of(world));
            self.tree = trees::tree(Choice::Rest, 1, &self.rules);
            self.world = Some(world);
        }
    }

    /// What it does with this tick: a new way to walk, a press of the key, or
    /// nothing new.
    ///
    /// # Panics
    ///
    /// Panics if the game does not have its seat, or if the world does not parse, which a
    /// test rules out.
    pub fn input(&mut self, view: &View) -> Option<Input> {
        match self.wish(view) {
            Input::Walk(way) => (way != view.walking).then_some(Input::Walk(way)),
            // It stands still first, and presses a key next tick.
            _ if view.walking.is_some() => Some(Input::Walk(None)),
            key => Some(key),
        }
    }

    /// What it would do this tick if it could do anything at once.
    fn wish(&mut self, view: &View) -> Input {
        self.learn(view.colony.world);
        self.recall(view);
        let lot = match &view.phase {
            Phase::Auction(market) => Some(market.lot),
            _ => None,
        };
        if lot != self.lot {
            (self.lot, self.seen) = (lot, None);
        }
        let eye = Eye {
            stirred: &self.stirred,
            ..self.temper.eye(self.seat, &view.colony, &self.rules)
        };
        match &view.phase {
            Phase::LandRush(rush) => {
                let bots = &self.rules.bots;
                let dice = &mut self.dice;
                let race = self.race.get_or_insert_with(|| Race {
                    start_at: view.tick + u64::from(roll(dice, bots.react_ticks)),
                    target: None,
                });
                race.input((view, rush), &eye, || stray(dice, bots.whim))
            }
            Phase::Turn(turn) if turn.seat == self.seat => errand::input(turn, &eye),
            Phase::Uprising(uprising) => match &uprising.stage {
                UprisingStage::Hunt(hunt) if hunt.seat == self.seat => {
                    let ticks = self.rules.bots.look_ticks.get();
                    let look = || Chase::look(uprising, hunt, (view.tick, ticks));
                    let seen = self.chase.filter(|chase| !chase.is_old(view.tick));
                    let chase = seen.unwrap_or_else(look);
                    self.chase = Some(chase);
                    chase.input(hunt, &self.rules.uprising)
                }
                _ => Input::Walk(None),
            },
            Phase::Auction(market) => {
                self.look(view, market);
                Input::Walk(Direction::from_axes(0, -self.act(market)))
            }
            Phase::Arrival(_)
            | Phase::Departure(_)
            | Phase::Standings { .. }
            | Phase::Turn(_)
            | Phase::Happening { .. }
            | Phase::Production(_)
            | Phase::Over => Input::Walk(None),
        }
    }

    /// Forgets what a phase is over for, and remembers whom it sees incited on its
    /// turn.
    fn recall(&mut self, view: &View) {
        if !matches!(view.phase, Phase::LandRush(_)) {
            self.race = None;
        }
        if !matches!(view.phase, Phase::Uprising(_)) {
            self.chase = None;
        }
        if view.phase.turn().is_none_or(|turn| turn.seat != self.seat) {
            self.stirred.clear();
            return;
        }
        for id in PlotId::all() {
            if view.colony.plot(id).is_incited() && !self.stirred.contains(&id) {
                self.stirred.push(id);
            }
        }
    }

    /// Looks at the market when it is time to, and starts over when that
    /// changes its mind.
    fn look(&mut self, view: &View, market: &Market) {
        let rules = &self.rules.bots;
        if self.seen.is_none() {
            self.whim = stray(&mut self.dice, rules.whim);
        } else if view.tick < self.look_at {
            return;
        }
        self.look_at = view.tick + u64::from(rules.look_ticks.get());
        let weights = self.temper.weights(&self.rules);
        let eye = self.temper.eye(self.seat, &view.colony, &self.rules);
        let (choice, sight) = match market.lot {
            Lot::Good(good) => {
                let whim = (&weights, self.whim);
                let ahead = eye.ahead(good);
                let mut sight = Sight::of(good, (market, self.seat, ahead), whim, &self.rules);
                let choice = sight.choose(&weights);
                if choice == Choice::Provoke {
                    sight.buy_up_to = BLUFF;
                }
                (choice, sight)
            }
            Lot::Plot(plot) => {
                let worth = eye.price(plot, self.whim);
                let sight = Sight::of_land(market, self.seat, worth, &weights);
                (Choice::Land, sight)
            }
        };
        if self.seen.is_none_or(|(before, _)| before != choice) {
            self.tree = trees::tree(choice, weights.patience.get(), &self.rules);
        }
        self.seen = Some((choice, sight));
    }

    /// Lets the tree take this tick, and returns which way it climbs.
    fn act(&mut self, market: &Market) -> i32 {
        let Some((_, sight)) = self.seen else {
            return 0;
        };
        let scene = Scene::new(market, self.seat, sight, &self.rules.market);
        self.tree.blackboard_mut().climb = None;
        // Trees count ticks themselves: no time passes in one, so none of the
        // crate's fractions reach the game.
        let tick = bonsai_bt::Event::from(UpdateArgs::zero_dt());
        self.tree.tick(&tick, &mut |step, board| {
            (scene.perform(*step.action, board), 0.0)
        });
        self.tree.blackboard().climb.unwrap_or(0)
    }
}

/// A number below `sides`, or 0 when that is 0.
fn roll(dice: &mut ChaCha8Rng, sides: u16) -> u32 {
    dice.next_u32() % u32::from(sides.max(1))
}

/// A percentage up to `whim` either side of 100.
fn stray(dice: &mut ChaCha8Rng, whim: u16) -> i32 {
    100 - i32::from(whim) + roll(dice, 2 * whim + 1) as i32
}
