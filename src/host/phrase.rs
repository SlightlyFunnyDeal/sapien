//! What people can say to each other, which is one of six things. How each is worded is up
//! to whoever shows it.

use serde::{Deserialize, Serialize};

/// Something to say to everybody.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phrase {
    /// What a cat says when there is nothing to say.
    Meow,
    /// Praise.
    Adequate,
    /// Somebody takes their time.
    Hurry,
    /// A price is too far from another.
    Halfway,
    /// Somebody took what another wanted.
    Mine,
    /// Somebody will be gone for a moment.
    Away,
}

impl Phrase {
    /// Every one of them, in the order of the keys that say them.
    pub const ALL: [Self; 6] = [
        Self::Meow,
        Self::Adequate,
        Self::Hurry,
        Self::Halfway,
        Self::Mine,
        Self::Away,
    ];
}
