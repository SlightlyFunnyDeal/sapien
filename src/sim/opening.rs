//! How a game opens and how its first round starts: who the traders are, the
//! ship landing them, and the ship leaving.

use serde::{Deserialize, Serialize};

use super::dice::Dice;
use super::{SEATS, Seat};

/// A cat's race. It decides the fur, the voice and the trader's [`Edge`](super::Edge).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Race {
    /// A hive mind, with one mind between all of them.
    #[default]
    Orange,
    /// Diplomats who never stop talking.
    Siamese,
    /// Frontier miners.
    MaineCoon,
    /// Stealth navigators.
    Void,
    /// Bankers.
    Tuxedo,
    /// Gene-engineers.
    Calico,
    /// Ancient sun priests.
    Sphynx,
    /// Fading aristocracy.
    Persian,
    /// No house, no charter.
    Stray,
}

impl Race {
    /// Every race, in the order the choice shows them.
    pub const ALL: [Self; 9] = [
        Self::Orange,
        Self::Siamese,
        Self::MaineCoon,
        Self::Void,
        Self::Tuxedo,
        Self::Calico,
        Self::Sphynx,
        Self::Persian,
        Self::Stray,
    ];

    /// What it is called.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Orange => "Orange",
            Self::Siamese => "Siamese",
            Self::MaineCoon => "Maine Coon",
            Self::Void => "Void",
            Self::Tuxedo => "Tuxedo",
            Self::Calico => "Calico",
            Self::Sphynx => "Sphynx",
            Self::Persian => "Persian",
            Self::Stray => "Stray",
        }
    }
}

/// The colour of a trader's suit, which is their colour everywhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[allow(missing_docs, reason = "a colour is its name")]
pub enum Suit {
    #[default]
    Red,
    Blue,
    Green,
    Purple,
}

impl Suit {
    /// Every suit, in the order the bots take what is left.
    pub const ALL: [Self; 4] = [Self::Red, Self::Blue, Self::Green, Self::Purple];

    /// What it is called, which is also what its wearer is called.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Red => "Red",
            Self::Blue => "Blue",
            Self::Green => "Green",
            Self::Purple => "Purple",
        }
    }
}

/// What a trader looks like.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Cat {
    /// Its fur.
    pub race: Race,
    /// Its colour.
    pub suit: Suit,
}

/// Every trader's cat: each person's as chosen, and each bot's by chance, in a
/// suit nobody has taken while one is left.
pub(in crate::sim) fn dress(seats: [Seat; SEATS], dice: &mut Dice) -> [Cat; SEATS] {
    let mut taken: Vec<Suit> = seats
        .iter()
        .filter_map(|seat| match seat {
            Seat::Person(cat) => Some(cat.suit),
            Seat::Bot => None,
        })
        .collect();
    seats.map(|seat| match seat {
        Seat::Person(cat) => cat,
        Seat::Bot => {
            let free = Suit::ALL.into_iter().find(|suit| !taken.contains(suit));
            let suit = free.unwrap_or_default();
            taken.push(suit);
            let race = dice.pick(&Race::ALL).unwrap_or_default();
            Cat { race, suit }
        }
    })
}

/// The ship on its way down, or up, and the ticks it has left.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Flight {
    /// Ticks until the ship is down, or gone.
    pub left: u16,
}

impl Flight {
    /// Counts a tick off, and returns whether the flight goes on.
    pub(in crate::sim) const fn step(&mut self) -> bool {
        self.left = self.left.saturating_sub(1);
        self.left > 0
    }
}
