//! S.A.P.I.E.N., a four-seat trading game with cats, as layers, each a
//! feature building on the one below:
//!
//! - `sim` (feature `sim`): the rules, deterministic and free of I/O, `bots`,
//!   which play by them, and `host`, which runs a game for its players;
//! - `game` (feature `game`): the Bevy plugin that puts them on screen;
//! - `audio` (feature `audio`): the sound, synthesized from the game's cues;
//! - `app` (feature `app`, on by default): the launcher the `sapien` binary
//!   calls.
//!
//! The library exists for that binary and makes no promise of a stable API.

#[cfg(feature = "app")]
mod app;
#[cfg(feature = "app")]
pub use app::run;
#[cfg(feature = "audio")]
pub mod audio;
#[cfg(feature = "sim")]
pub mod bots;
#[cfg(feature = "game")]
pub mod game;
#[cfg(feature = "sim")]
pub mod host;
#[cfg(feature = "sim")]
pub mod sim;
