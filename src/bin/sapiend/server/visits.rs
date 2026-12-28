//! Who came and what became of them, in a file for each day. Whoever runs the server finds
//! out from it whom to keep out.

use std::fmt::{self, Display, Formatter};

use russh::keys::ssh_key::Fingerprint;
use sapien::host::{Code, Denial};
use sapien::sim::Suit;

use super::table::Comer;

/// How many seconds a day has.
pub(super) const DAY: u64 = 24 * 60 * 60;

/// Somebody who came, and wanted the game with this code or a new one.
#[derive(Debug)]
pub(super) struct Visit {
    pub code: Option<Code>,
    pub outcome: Outcome,
    pub comer: Comer,
}

/// What became of them.
#[derive(Debug)]
pub(super) enum Outcome {
    /// They wait for a game to begin.
    Waits,
    /// They are in one that has, in this suit.
    Plays(Suit),
    Denied(Denial),
}

impl Display for Visit {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let code = self.code.map_or("----".into(), |code| code.to_string());
        let outcome = match &self.outcome {
            Outcome::Waits => "waits",
            Outcome::Plays(suit) => &suit.name().to_lowercase(),
            Outcome::Denied(denial) => match denial {
                Denial::NoSuchGame => "no-such-game",
                Denial::Full => "full",
                Denial::Elsewhere => "elsewhere",
                Denial::Closing => "closing",
                Denial::Busy => "busy",
                Denial::Version(_) => "version",
                Denial::Banned => "banned",
            },
        };
        let (key, from) = (Fingerprint::Sha256(self.comer.who.0), self.comer.from);
        write!(f, "{code} {outcome:<12} {key} {from}")
    }
}

/// The date of a day, counted from 1970-01-01. Years are taken to begin in March, so that
/// a leap day comes last.
pub(super) fn date(day: u64) -> String {
    // From the first of March in the year 0. The calendar repeats every 400 years.
    let day = day + 719_468;
    let (ages, day) = (day / 146_097, day % 146_097);
    let year = (day - day / 1_460 + day / 36_524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    // The months from March on have 31, 30, 31, 30 and 31 days, over and over.
    let month = (5 * day + 2) / 153;
    let day = day - (153 * month + 2) / 5 + 1;
    let (month, later) = if month < 10 {
        (month + 3, 0)
    } else {
        (month - 9, 1)
    };
    format!("{:04}-{month:02}-{day:02}", 400 * ages + year + later)
}

/// The time of day so many seconds after midnight.
pub(super) fn time(seconds: u64) -> String {
    let (hours, minutes) = (seconds / 3600 % 24, seconds / 60 % 60);
    format!("{hours:02}:{minutes:02}:{:02}", seconds % 60)
}
