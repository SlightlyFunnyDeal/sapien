//! What befell the colony and its traders in many games.

use sapien::host::Host;
use sapien::sim::{ColonyEvent, Event, Gain, View};

/// How often each thing happened.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct EventTally {
    /// The colony's events, by kind.
    pub colony: [u64; ColonyEvent::ALL.len()],
    /// The traders' own, good and bad, and the credits they came to.
    pub good: u64,
    pub bad: u64,
    pub credits: i64,
    /// Beacons that lit up, and those a cat got to.
    pub lit: u64,
    pub salvaged: u64,
}

impl EventTally {
    /// Takes down what a tick brought, where `before` is how things stood.
    pub fn hear(&mut self, events: &[Event], (before, after): (&View, &View), host: &Host) {
        for event in events {
            match event {
                Event::Happened(event) => self.colony[*event as usize] += 1,
                Event::BeaconLit => self.lit += 1,
                Event::Salvaged { .. } => self.salvaged += 1,
                _ => {}
            }
        }
        let seat = |view: &View| view.phase.turn().map(|turn| turn.seat);
        let Some(now) = seat(after).filter(|now| seat(before) != Some(*now)) else {
            return;
        };
        // Only the trader it happens to can see it.
        let own = host.view(now).phase;
        let Some(incident) = own.turn().and_then(|turn| turn.incident) else {
            return;
        };
        if incident.gain.is_good() {
            self.good += 1;
        } else {
            self.bad += 1;
        }
        if let Gain::Credits(credits) = incident.gain {
            self.credits += i64::from(credits);
        }
    }

    pub fn add(&mut self, other: Self) {
        for (times, more) in self.colony.iter_mut().zip(other.colony) {
            *times += more;
        }
        self.good += other.good;
        self.bad += other.bad;
        self.credits += other.credits;
        self.lit += other.lit;
        self.salvaged += other.salvaged;
    }

    /// What it came to in this many games.
    pub fn told(&self, games: f64) -> String {
        let each = |count: u64| count as f64 / games;
        let kinds: Vec<_> = ColonyEvent::ALL
            .into_iter()
            .zip(self.colony)
            .map(|(event, times)| format!("{event:?} {:.1}", each(times)))
            .collect();
        format!(
            "Events a game: {}.\nTraders have {:.1} good ones and {:.1} bad ones of their own, \
             for {:.0} credits in all. {:.1} beacons light up and {:.1} are fetched.",
            kinds.join(", "),
            each(self.good),
            each(self.bad),
            self.credits as f64 / games,
            each(self.lit),
            each(self.salvaged)
        )
    }
}
