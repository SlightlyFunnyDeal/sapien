//! The host: runs one game for whoever is in it. It seats the bots, passes
//! people's inputs to the rules, and tells each person what they may know.
//! It has no clock, so whoever owns it says when a tick passes.

mod code;
mod far;
mod guest;
#[cfg(test)]
pub mod hall;
mod log;
mod name;
mod phrase;
mod room;
mod slow;
#[cfg(test)]
mod tests;
mod wire;

pub use code::Code;
pub use far::{Contact, Far};
pub use guest::Guest;
use log::{DIGEST, digest};
pub use log::{Kept, Log};
pub use name::Name;
pub use phrase::Phrase;
pub use room::{Room, Who, temper};
pub use slow::Slow;
pub use wire::{
    Begin, Choice, ClientMsg, Denial, Greeting, Hello, Line, News, PORT, SERVICE, ServerMsg,
    Sitter, Tick, Waiting, pack, read, unpack, write,
};

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::bots::{Bot, Temper};
use crate::sim::{
    Cat, Event, Game, Input, Journey, Phase, Rules, SEATS, Seat, SeatId, TICKS_PER_SECOND, View,
    World,
};

/// How long one tick of the rules lasts, for whoever owns a host.
pub const TICK: Duration = Duration::from_millis(1000 / TICKS_PER_SECOND as u64);

/// Who sits in a seat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Player {
    /// Someone who sends inputs, as the cat they chose.
    Person(Cat),
    /// A bot the host plays.
    Bot(Temper),
}

impl From<Player> for Seat {
    fn from(player: Player) -> Self {
        match player {
            Player::Person(cat) => Self::Person(cat),
            Player::Bot(_) => Self::Bot,
        }
    }
}

/// What a tick brought one person.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Update {
    /// What their seat may know now.
    pub view: View,
    /// What happened in the tick.
    pub events: Vec<Event>,
    /// What people said since the one before, and from which seat.
    pub said: Vec<(SeatId, Phrase)>,
}

/// A game being played, and the bots in it.
#[derive(Debug, Clone)]
pub struct Host {
    game: Game,
    players: [Player; SEATS],
    bots: Vec<Bot>,
    /// What people have sent since the last tick, oldest first.
    inputs: Vec<(SeatId, Input)>,
    log: Log,
}

impl Host {
    /// Opens a game with these players, by seat, for whom the rules are as they
    /// are on `world`, where `given` are without what any world changes. The seed decides
    /// everything left to chance, the bots' whims included.
    ///
    /// # Panics
    ///
    /// Panics if the world's port is not on the map.
    #[must_use]
    pub fn new(given: Rules, world: &World, players: [Player; SEATS], seed: u64) -> Self {
        let bots = SeatId::ALL
            .into_iter()
            .zip(players)
            .filter_map(|(seat, player)| match player {
                Player::Person(_) => None,
                Player::Bot(temper) => Some(Bot::new(temper, seat, &given, seed)),
            })
            .collect();
        Self {
            game: Game::new(given, world, players.map(Seat::from), seed),
            players,
            bots,
            inputs: Vec::new(),
            log: Log::new(seed),
        }
    }

    /// Takes what a person asks for, to be played in the next tick. Anything
    /// for a seat no person has is ignored.
    pub fn handle(&mut self, seat: SeatId, input: Input) {
        if matches!(
            self.players.get(usize::from(seat.0)),
            Some(Player::Person(_))
        ) {
            self.inputs.push((seat, input));
        }
    }

    /// Has the bot in `seat` play by `rules` from now on, such as another
    /// difficulty's, while the game and the other bots keep theirs. They are without what
    /// a world changes. A seat no bot plays is left as it is.
    pub fn train(&mut self, seat: SeatId, rules: &Rules) {
        let bots = self.bots.iter_mut().filter(|bot| bot.seat() == seat);
        bots.for_each(|bot| bot.retrain(rules));
    }

    /// Has `player` play from `seat` from the next tick on, whoever did before. The cat
    /// there stays the one it is and stops, and whatever was asked for it since the last
    /// tick is dropped. A seat the game does not have is ignored.
    pub fn hand_over(&mut self, seat: SeatId, player: Player) {
        let Some(place) = self.players.get_mut(usize::from(seat.0)) else {
            return;
        };
        *place = player;
        self.bots.retain(|bot| bot.seat() != seat);
        self.inputs.retain(|(whose, _)| *whose != seat);
        if let Player::Bot(temper) = player {
            let (rules, seed) = (self.game.given(), self.log.seed);
            self.bots.push(Bot::new(temper, seat, rules, seed));
        }
        self.game.seat(seat, player.into());
        self.log.seated.push((self.log.ticks, seat, player));
    }

    /// Plays one tick, and returns what happened in it.
    pub fn step(&mut self) -> Vec<Event> {
        let mut inputs = std::mem::take(&mut self.inputs);
        self.log.take_down(&inputs);
        for bot in &mut self.bots {
            let input = bot.input(&self.game.view(bot.seat()));
            inputs.extend(input.map(|input| (bot.seat(), input)));
        }
        self.game.step(&inputs)
    }

    /// Plays one tick, and returns what it brought each person.
    pub fn tick(&mut self) -> Vec<(SeatId, Update)> {
        let events = self.step();
        let people = SeatId::ALL.into_iter().zip(self.players);
        people
            .filter(|(_, player)| matches!(player, Player::Person(_)))
            .map(|(seat, _)| {
                let update = Update {
                    view: self.game.view(seat),
                    events: events.clone(),
                    said: Vec::new(),
                };
                (seat, update)
            })
            .collect()
    }

    /// What people have done in this game so far, up to the last tick, and which seats
    /// changed hands.
    #[must_use]
    pub const fn log(&self) -> &Log {
        &self.log
    }

    /// Plays everything in `log` again, and calls `each` after every tick with what
    /// happened in it. On a game just opened with the log's seed, and the same
    /// rules, world and players, it comes to the same game.
    pub fn replay(&mut self, log: &Log, mut each: impl FnMut(&Self, &[Event])) {
        let mut inputs = log.inputs.iter().peekable();
        let mut seated = log.seated.iter().peekable();
        for tick in 0..log.ticks {
            while let Some((_, seat, player)) = seated.next_if(|(at, ..)| *at <= tick) {
                self.hand_over(*seat, *player);
            }
            while let Some((_, seat, input)) = inputs.next_if(|(at, ..)| *at <= tick) {
                self.handle(*seat, *input);
            }
            let events = self.step();
            each(self, &events);
        }
        for (_, seat, player) in seated {
            self.hand_over(*seat, *player);
        }
    }

    /// A number for the game as it stands, its rules, its dice and all that is hidden in
    /// it included, but not what its bots have in mind. Two games that differ in any of it
    /// have different ones, but for chance.
    #[must_use]
    pub fn mark(&self) -> u64 {
        digest(DIGEST, format!("{:?}", self.game).as_bytes())
    }

    /// What the game is doing.
    #[must_use]
    pub const fn phase(&self) -> &Phase {
        self.game.phase()
    }

    /// How far it is on its way from world to world.
    pub(in crate::host) const fn journey(&self) -> &Journey {
        self.game.journey()
    }

    /// Whether a bot has the turn or the hunt.
    pub(in crate::host) fn is_bots_turn(&self) -> bool {
        self.phase().acting().is_some_and(|seat| self.has_bot(seat))
    }

    fn has_bot(&self, seat: SeatId) -> bool {
        matches!(self.players[usize::from(seat.0)], Player::Bot(_))
    }

    /// What `seat` may know now.
    #[must_use]
    pub fn view(&self, seat: SeatId) -> View {
        self.game.view(seat)
    }
}
