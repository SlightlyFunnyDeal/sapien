//! What the two ends of a line say to each other. A frame is the length of a message in
//! four bytes, the lowest first, and then the message in postcard.

use std::fmt::Debug;
use std::io::{self, Read, Write};
use std::time::Duration;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use super::{Code, DIGEST, Name, Phrase, Update, digest};
use crate::sim::{Cat, Input, Opening, Rules, SEATS, SeatId, World, WorldId};

/// The longest message there can be, in bytes. An update is about a hundredth of it.
const MOST: usize = 64 * 1024;

/// What a server is asked for over SSH.
pub const SERVICE: &str = "sapien";
/// The port it answers on unless it is told otherwise.
pub const PORT: u16 = 2222;

/// What the fixed games come to, with the rules' numbers and how everything is laid out that
/// goes over a line or into a file. The test that plays the games says what it is now.
/// Versions with the same one play together, and go on with each other's games.
pub(in crate::host) const GAME: u64 = 11_322_839_248_961_182_195;

/// The first thing each end says, before anything else, to find out whether both play the
/// same game. How it is written never changes, so that any two versions can read it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Greeting {
    /// The version's name, such as `0.1.0`.
    pub version: String,
    /// A number for how the game plays and for what goes over a line.
    pub game: u64,
}

impl Greeting {
    /// What this version is called.
    pub const VERSION: &str = env!("CARGO_PKG_VERSION");

    /// What this version says.
    ///
    /// # Panics
    ///
    /// Panics if the rules or a world don't parse, which a test rules out.
    #[must_use]
    pub fn new() -> Self {
        Self {
            version: Self::VERSION.into(),
            // The numbers once more, as somebody may change one and never run that test.
            game: digest(digest(DIGEST, &GAME.to_le_bytes()), numbers().as_bytes()),
        }
    }

    /// Whether whoever says this plays the same game, whatever their version is called.
    #[must_use]
    pub const fn plays_with(&self, other: &Self) -> bool {
        self.game == other.game
    }
}

/// Every number of the rules and the worlds, as text.
pub(in crate::host) fn numbers() -> String {
    format!("{:?}{:?}", Rules::standard(), WorldId::ALL.map(World::of))
}

impl Default for Greeting {
    fn default() -> Self {
        Self::new()
    }
}

/// Which game somebody wants to play, and as whom.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hello {
    /// The game with this code, or a new one.
    pub code: Option<Code>,
    /// Whether they want to play with strangers. It is then the game with that code if they
    /// have a place there, and otherwise one that has a place for them.
    pub is_open: bool,
    /// What they go by.
    pub name: Name,
    /// The cat they come as, unless theirs is there already. It can be changed until the
    /// game begins.
    pub cat: Cat,
    /// What a new game is opened with, unless that is changed before it begins.
    pub opening: Opening,
    /// Whether bots' turns go by at twice the speed there.
    pub is_quick: bool,
}

/// What can be chosen before a game begins.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Choice {
    /// The colour of their suit, of those nobody else has.
    Suit,
    /// The race of their cat.
    Race,
    /// Whether the game may begin, as far as they are concerned.
    Ready,
    /// The world. This and what follows is for the first of them to choose.
    World,
    /// How sharply bots play.
    Difficulty,
    /// Which mode it is.
    Mode,
    /// Whether bots' turns go by at twice the speed.
    Speed,
}

/// What whoever plays says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClientMsg {
    /// Which game they want. It comes first, and once.
    Hello(Hello),
    /// This is to have its next value before the game begins, or the one before. As it is a
    /// step, none is lost however long the line is, and two people can't have one suit.
    Choose {
        /// What changes.
        what: Choice,
        /// Whether it goes back.
        is_back: bool,
    },
    /// The game is to begin with who is there. Only the first of them can say so, and
    /// among strangers nobody.
    Start,
    /// Something they ask for, with the tick that was on their screen.
    Input(Input, u64),
    /// Only the tick on their screen, which tells how long the line is.
    At(u64),
    /// They are at the keys again and want their seat back from a bot.
    Back,
    /// They say this to everybody.
    Say(Phrase),
}

/// What they are told.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ServerMsg {
    /// They can't play, and the line ends here.
    Denied(Denial),
    /// The game has not begun, and this is who is there and what is chosen. It comes again
    /// whenever that changes.
    Waiting(Waiting),
    /// The game begins, or they are in one that has.
    Begin(Begin),
    /// What a tick brought them.
    Tick(Box<Tick>),
    /// Somebody said this while no game is on. They are counted in the order people came,
    /// from 0, and had this seat in the game before, if they were in one. In a game it
    /// comes with a tick.
    Said(u8, Option<SeatId>, Phrase),
}

/// Why somebody can't play.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Denial {
    /// No game has this code, or none any more.
    NoSuchGame,
    /// People have all the seats.
    Full,
    /// The same person plays over a newer line.
    Elsewhere,
    /// The server takes no new games, as it is about to stop.
    Closing,
    /// There are too many games, or lines, or wrong codes.
    Busy,
    /// The server has a version that plays otherwise, which is called this. Whoever opened
    /// the line finds that out from the greeting, and no server says it.
    Version(String),
    /// Whoever runs the server doesn't want them there.
    Banned,
}

/// Who is there before a game begins.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Waiting {
    /// What to tell others who want to play. Among strangers it only leads back whoever
    /// has a place there.
    pub code: Code,
    /// What the game will be opened with.
    pub opening: Opening,
    /// Whether bots' turns will go by at twice the speed.
    pub is_quick: bool,
    /// Everybody who is there, in the order they came. The first of them chooses what the
    /// game is opened with, and begins it unless a clock does.
    pub people: Vec<Sitter>,
    /// Which of them is told this.
    pub you: u8,
    /// How many seconds are left until the game begins by itself, among strangers, or after
    /// it until the room is closed.
    pub clock: Option<u8>,
}

impl Waiting {
    /// Whether it can be true: there are no more people than seats, and whoever is told is
    /// one of them.
    pub(in crate::host) fn is_sound(&self) -> bool {
        self.people.len() <= SEATS && usize::from(self.you) < self.people.len()
    }
}

/// Somebody who waits for a game to begin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sitter {
    /// What they go by.
    pub name: Name,
    /// Their cat, as they have it now.
    pub cat: Cat,
    /// Whether the game may begin, as far as they are concerned.
    pub is_ready: bool,
}

impl Sitter {
    /// What to call them: their name, or without one the colour of their suit.
    #[must_use]
    pub fn called(&self) -> String {
        self.name.or(self.cat.suit)
    }
}

/// What a tick of a game brought somebody, with their seat as the first one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tick {
    /// How many ticks after it is on their screen something they ask for is played.
    pub lag: u8,
    /// What the people in each seat go by. As somebody can come at any time and a message
    /// be left out for a slow line, every tick says it.
    pub names: [Name; SEATS],
    /// What they may know now, and what happened.
    pub update: Update,
}

/// A game as somebody finds it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Begin {
    /// The game's code, to come back to it.
    pub code: Code,
    /// What it was opened with.
    pub opening: Opening,
    /// How many games the same room had before it.
    pub nth: u32,
    /// Whether it is one with strangers.
    pub is_open: bool,
    /// How it stands, like a tick that has brought them there.
    pub now: Box<Tick>,
}

/// What comes out of a line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum News {
    /// It leads to a server that plays the same game, for the first time or again.
    Open,
    /// The other end said this.
    Said(ServerMsg),
    /// It is cut, and this is what is known of the reason. It tries again by itself.
    Lost(String),
}

/// The way to a game that is far away. Nothing in it waits.
pub trait Line: Debug + Send + Sync + 'static {
    /// Sends this on its way. While the line is cut it is lost.
    fn send(&mut self, message: ClientMsg);

    /// The next thing that has come, if one has. After [`ServerMsg::Denied`] there is
    /// nothing more.
    fn poll(&mut self) -> Option<News>;

    /// Lets this much time pass, for a line that has no clock of its own.
    fn pass(&mut self, _elapsed: Duration) {}
}

/// The frame of one message.
///
/// # Errors
///
/// Returns [`io::ErrorKind::Other`] for something that can't be put in one.
pub fn pack(message: &impl Serialize) -> io::Result<Vec<u8>> {
    let mut frame = postcard::to_extend(message, vec![0; 4]).map_err(io::Error::other)?;
    let length = u32::try_from(frame.len() - 4).map_err(io::Error::other)?;
    frame[..4].copy_from_slice(&length.to_le_bytes());
    Ok(frame)
}

/// The message in a frame, without its length.
///
/// # Errors
///
/// Returns [`io::ErrorKind::InvalidData`] for a message that makes no sense.
pub fn unpack<M: DeserializeOwned>(message: &[u8]) -> io::Result<M> {
    postcard::from_bytes(message)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error.to_string()))
}

/// Writes one message, in one piece.
///
/// # Errors
///
/// Returns what the stream does, and what [`pack`] does.
pub fn write(to: &mut impl Write, message: &impl Serialize) -> io::Result<()> {
    to.write_all(&pack(message)?)
}

/// Waits for one message.
///
/// # Errors
///
/// Returns what the stream does, and [`io::ErrorKind::InvalidData`] for a message that is
/// longer than 64 kB or makes no sense.
pub fn read<M: DeserializeOwned>(from: &mut impl Read) -> io::Result<M> {
    let mut length = [0; 4];
    from.read_exact(&mut length)?;
    let length = u32::from_le_bytes(length) as usize;
    if length > MOST {
        let why = "the message is too long";
        return Err(io::Error::new(io::ErrorKind::InvalidData, why));
    }
    let mut message = vec![0; length];
    from.read_exact(&mut message)?;
    unpack(&message)
}
