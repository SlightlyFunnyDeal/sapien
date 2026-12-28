//! What makes a game: its seed, what people did in it and which seats changed
//! hands. The bots and everything left to chance follow from the seed, so a game
//! can be played again from this alone.

use serde::{Deserialize, Serialize};

use super::{Host, Player};
use crate::sim::{Input, Opening, Rules, SEATS, SeatId, World};

/// Everything people did in one game, and how long it has gone on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Log {
    pub(in crate::host) seed: u64,
    pub(in crate::host) ticks: u64,
    /// The tick each input was played in, whose it was and what, oldest first.
    pub(in crate::host) inputs: Vec<(u64, SeatId, Input)>,
    /// Who got which seat while the game went on, and from which tick, oldest first.
    pub(in crate::host) seated: Vec<(u64, SeatId, Player)>,
}

impl Log {
    /// A game nobody has done anything in yet.
    pub(in crate::host) const fn new(seed: u64) -> Self {
        Self {
            seed,
            ticks: 0,
            inputs: Vec::new(),
            seated: Vec::new(),
        }
    }

    /// The seed the game was opened with.
    #[must_use]
    pub const fn seed(&self) -> u64 {
        self.seed
    }

    /// Everything people asked for, oldest first.
    #[cfg(test)]
    pub fn inputs(&self) -> impl Iterator<Item = Input> {
        self.inputs.iter().map(|(_, _, input)| *input)
    }

    /// How many ticks have been played.
    #[must_use]
    pub const fn ticks(&self) -> u64 {
        self.ticks
    }

    /// Takes down a tick and what people did in it.
    pub(in crate::host) fn take_down(&mut self, inputs: &[(SeatId, Input)]) {
        let tick = self.ticks;
        let inputs = inputs.iter().map(|&(seat, input)| (tick, seat, input));
        self.inputs.extend(inputs);
        self.ticks += 1;
    }
}

/// The first byte of a game that is kept, another one whenever what follows it is laid
/// out differently. It is in the number that versions know each other by, so with another
/// one they don't play together.
pub(in crate::host) const FORMAT: u8 = 3;

/// A game as far as it got, with all it takes to play it again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kept {
    /// What it was opened with.
    pub opening: Opening,
    /// Who played when it began, by seat.
    pub players: [Player; SEATS],
    /// What everybody did.
    pub log: Log,
    /// The mark it came to.
    pub mark: u64,
}

impl Kept {
    /// The game as the bytes of a file: the format, all that is here, and a digest of both.
    ///
    /// # Panics
    ///
    /// Never, as everything in it knows its own length, which is all postcard asks.
    #[must_use]
    pub fn packed(&self) -> Vec<u8> {
        let mut bytes = postcard::to_extend(self, vec![FORMAT]).expect("it knows its length");
        let sum = digest(DIGEST, &bytes);
        bytes.extend(sum.to_le_bytes());
        bytes
    }

    /// The game those bytes are of. There is none if they are damaged or in another format.
    #[must_use]
    pub fn opened(bytes: &[u8]) -> Option<Self> {
        let (bytes, sum) = bytes.split_last_chunk()?;
        if digest(DIGEST, bytes) != u64::from_le_bytes(*sum) {
            return None;
        }
        postcard::from_bytes(bytes.strip_prefix(&[FORMAT])?).ok()
    }

    /// The game played again, where `given` are the rules without what it was opened
    /// with. It has the same mark unless the game plays otherwise now.
    ///
    /// # Panics
    ///
    /// Panics if the world does not parse, which a test rules out.
    #[must_use]
    pub fn again(&self, given: &Rules) -> Host {
        let (rules, world) = (self.opening.rules(given), World::of(self.opening.world));
        let mut host = Host::new(rules, &world, self.players, self.log.seed);
        host.replay(&self.log, |_, _| {});
        host
    }
}

/// What a [`digest`] of nothing is, to start one from.
pub(in crate::host) const DIGEST: u64 = 0xcbf2_9ce4_8422_2325;

/// Takes `bytes` into a digest: a 64-bit FNV-1a hash, the same on every platform
/// and in every version. It tells a mistake and not a forgery.
pub(in crate::host) fn digest(so_far: u64, bytes: &[u8]) -> u64 {
    bytes.iter().fold(so_far, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x100_0000_01b3)
    })
}
