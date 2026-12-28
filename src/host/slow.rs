//! A line with a game at its other end and no network between: to try how the game plays
//! from far away, and to test it.

use std::collections::VecDeque;
use std::time::Duration;

use super::guest::Company;
use super::wire::{ClientMsg, Line, News, ServerMsg};
use super::{Guest, Host, TICK, guest};
use crate::sim::SeatId;

/// A game that is played by the person in its first seat, over a line that takes its time.
#[derive(Debug)]
pub struct Slow {
    pub(in crate::host) host: Host,
    guest: Guest,
    /// How long a message takes, one way.
    trip: Duration,
    /// How long the game has been on, and when its next tick is.
    clock: Duration,
    next: Duration,
    /// What is on its way to the game and back, and when it arrives, oldest first.
    up: VecDeque<(Duration, ClientMsg)>,
    down: VecDeque<(Duration, ServerMsg)>,
}

impl Slow {
    /// `host` at the end of a line that takes `round_trip` there and back.
    #[must_use]
    pub fn new(host: Host, round_trip: Duration) -> Self {
        Self {
            host,
            guest: Guest::default(),
            trip: round_trip / 2,
            clock: Duration::ZERO,
            next: TICK,
            up: VecDeque::new(),
            down: VecDeque::new(),
        }
    }

    /// Plays a tick, as a server does.
    fn tick(&mut self) {
        let (clock, now) = (self.clock, self.host.log().ticks());
        while let Some((_, message)) = self.up.pop_front_if(|(due, _)| *due <= clock) {
            self.guest.hear(&message, now);
        }
        let guests = vec![(SeatId::FIRST, &mut self.guest)];
        let nobody = Company::default();
        let told = guest::tick(&mut self.host, &nobody, guests, false).into_iter();
        self.down.extend(told.map(|told| (clock + self.trip, told)));
    }
}

impl Line for Slow {
    fn send(&mut self, message: ClientMsg) {
        self.up.push_back((self.clock + self.trip, message));
    }

    fn poll(&mut self) -> Option<News> {
        let clock = self.clock;
        let (_, message) = self.down.pop_front_if(|(due, _)| *due <= clock)?;
        Some(News::Said(message))
    }

    fn pass(&mut self, elapsed: Duration) {
        let end = self.clock + elapsed;
        while self.next <= end {
            self.clock = self.next;
            self.next += TICK;
            self.tick();
        }
        self.clock = end;
    }
}
