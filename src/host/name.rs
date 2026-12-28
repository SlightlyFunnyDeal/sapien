//! What people call each other before a game and on its summaries.

use std::fmt::{self, Display, Formatter};
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::sim::Suit;

/// What somebody goes by: up to eight capital letters, digits and hyphens, all of which
/// the game can draw. It may be empty, for whoever gave none.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Name {
    /// What it doesn't fill is zero.
    letters: [u8; Self::LONGEST],
}

impl Name {
    /// How many letters it has at the most.
    pub const LONGEST: usize = 8;

    /// That of whoever gave none.
    pub const NONE: Self = Self {
        letters: [0; Self::LONGEST],
    };

    /// What to call whoever goes by this name: the colour of their suit if they gave none.
    #[must_use]
    pub fn or(self, suit: Suit) -> String {
        if self == Self::NONE {
            suit.name().into()
        } else {
            self.to_string()
        }
    }
}

impl Display for Name {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let mut letters = self.letters.iter().filter(|letter| **letter != 0);
        letters.try_for_each(|letter| write!(f, "{}", char::from(*letter)))
    }
}

/// Reads a name in capitals or not. The error says what one looks like.
impl FromStr for Name {
    type Err = &'static str;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let is_plain = |letter: u8| letter.is_ascii_alphanumeric() || letter == b'-';
        if text.len() > Self::LONGEST || !text.bytes().all(is_plain) {
            return Err("a name is up to eight letters, digits and hyphens");
        }
        let mut name = Self::NONE;
        name.letters[..text.len()].copy_from_slice(text.to_ascii_uppercase().as_bytes());
        Ok(name)
    }
}

impl TryFrom<String> for Name {
    type Error = &'static str;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        text.parse()
    }
}

impl From<Name> for String {
    fn from(name: Name) -> Self {
        name.to_string()
    }
}
