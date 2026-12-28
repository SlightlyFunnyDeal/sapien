//! Where the game is that is played: in this program, or at the other end of a line.

use std::time::Duration;

use crate::host::{Far, Host, Slow, Update};
use crate::sim::{Input, Rules};

use super::SEAT;

/// Where a game is.
#[derive(Debug)]
pub(super) enum Source {
    /// Here, for one person.
    Here(Box<Host>),
    /// Somebody else runs it, and it goes on whatever this client does.
    Far(Box<Far>),
}

impl Source {
    /// The game `host` has: here, or as if it were `lag` away, there and back.
    pub fn new(host: Host, lag: Duration) -> Self {
        if lag.is_zero() {
            Self::Here(Box::new(host))
        } else {
            Self::Far(Box::new(Far::new(Box::new(Slow::new(host, lag)))))
        }
    }

    /// The line to whoever runs it, if that is not this program.
    pub const fn far(&self) -> Option<&Far> {
        match self {
            Self::Here(_) => None,
            Self::Far(far) => Some(far),
        }
    }

    /// Asks for something while the tick `at` is on screen.
    pub fn say(&mut self, input: Input, at: u64) {
        match self {
            Self::Here(host) => host.handle(SEAT, input),
            Self::Far(far) => far.say(input, at),
        }
    }

    /// The next tick as this client is to see it. One from far away may not have come
    /// yet, and after a long wait there are several to be shown at once.
    pub fn next(&mut self, rules: &Rules) -> Vec<Update> {
        match self {
            Self::Here(host) => host.tick().into_iter().map(|(_, update)| update).collect(),
            Self::Far(far) => far.next(rules),
        }
    }
}
