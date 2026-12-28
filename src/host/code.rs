//! The code of a game, which friends tell each other to play it together.

use std::fmt::{self, Display, Formatter};
use std::str::FromStr;

use serde::{Deserialize, Serialize};

/// No vowels, so a code never spells a word, and no Y, which would pass for one.
const LETTERS: &[u8; 20] = b"BCDFGHJKLMNPQRSTVWXZ";

/// Four letters that lead to a game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Code([u8; Self::LENGTH]);

impl Code {
    /// How many letters each has.
    pub const LENGTH: usize = 4;
    /// How many there are.
    pub const COUNT: u32 = (LETTERS.len() as u32).pow(Self::LENGTH as u32);

    /// One of them, counted round and round.
    #[must_use]
    pub fn nth(at: u32) -> Self {
        let count = LETTERS.len() as u32;
        Self(std::array::from_fn(|place| {
            LETTERS[(at / count.pow(place as u32) % count) as usize]
        }))
    }
}

impl Display for Code {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let mut letters = self.0.iter().copied().map(char::from);
        letters.try_for_each(|letter| write!(f, "{letter}"))
    }
}

/// Reads a code in capitals or not. The error says what one looks like.
impl FromStr for Code {
    type Err = &'static str;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let letters = text.to_ascii_uppercase();
        match <[u8; Self::LENGTH]>::try_from(letters.as_bytes()) {
            Ok(code) if code.iter().all(|letter| LETTERS.contains(letter)) => Ok(Self(code)),
            _ => Err("a code is four letters, without vowels or a Y"),
        }
    }
}

impl TryFrom<String> for Code {
    type Error = &'static str;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        text.parse()
    }
}

impl From<Code> for String {
    fn from(code: Code) -> Self {
        code.to_string()
    }
}
