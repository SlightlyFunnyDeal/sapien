//! What is chosen from the title for the next game: the world, how hard the bots
//! play, what kind of game it is, how fast bots' turns go by, and the sound.

pub(in crate::game) mod lasting;

use bevy_app::App;
use bevy_ecs::prelude::Resource;
use plurimus::bevy_input::keyboard::KeyCode;
use serde::{Deserialize, Serialize};

use super::cue::Sound;
use super::input::{axes, is_choice};
use super::panel::Contents;
use super::pause::Open;
use super::play::{Play, SPEEDS};
use super::rows::{Row, Rows};
use crate::sim::{Difficulty, Mode, Opening, WorldId};

/// The settings for the next game.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(in crate::game) struct Settings {
    pub world: WorldId,
    pub difficulty: Difficulty,
    #[serde(alias = "length")]
    pub mode: Mode,
}

/// The row of the world, which the bottom line says more about.
pub(in crate::game) const WORLD: usize = 0;
/// The row of the mode, which it says more about too.
pub(in crate::game) const MODE: usize = 2;
/// The row under all of them, which closes the box.
pub(in crate::game) const BACK: usize = 5;

impl Settings {
    /// What a game with them is opened with.
    pub const fn opening(self) -> Opening {
        Opening {
            world: self.world,
            difficulty: self.difficulty,
            mode: self.mode,
        }
    }

    /// Changes the setting that is chosen while they are open: Left and Right go
    /// round its values, and Space and Enter go on to its next one. `m` goes on
    /// to the next sound from any row, also in the box for games on servers unless it is a
    /// letter there. Bot speed and sound are the game's own.
    pub fn turn(&mut self, open: Open, key: KeyCode, (play, sound): (&mut Play, &mut Sound)) {
        let is_for_sound = match open {
            Open::Settings(_) => true,
            Open::Online(row) => !row.is_typed(),
            _ => false,
        };
        if is_for_sound && key == KeyCode::KeyM {
            return sound.turn(1);
        }
        let Open::Settings(line) = open else { return };
        let x = if is_choice(key) {
            1
        } else {
            axes(key).unwrap_or_default().0
        };
        match line {
            _ if x == 0 => {}
            WORLD => {
                let at = self.world as usize;
                self.world = WorldId::ALL[turned(at, x, WorldId::ALL.len())];
            }
            1 => {
                let at = self.difficulty as usize;
                self.difficulty = Difficulty::ALL[turned(at, x, Difficulty::ALL.len())];
            }
            MODE => {
                let at = self.mode as usize;
                self.mode = Mode::ALL[turned(at, x, Mode::ALL.len())];
            }
            3 => {
                let at = SPEEDS.iter().position(|it| *it == play.speed);
                play.speed = SPEEDS[turned(at.unwrap_or(0), x, SPEEDS.len())];
            }
            4 => sound.turn(x),
            _ => {}
        }
    }

    /// What their box shows while this row is marked.
    pub fn contents(self, play: &Play, sound: Sound, marked: usize) -> Contents {
        let mut all = Vec::from(opened_with(self.opening()));
        all.extend([
            speed(play.speed),
            Row::Turned("SOUND", sound.name().to_uppercase()),
            Row::Gap,
            Row::Deed("BACK"),
        ]);
        Contents {
            heading: "SETTINGS",
            rows: Rows { all, marked },
        }
    }
}

/// The rows for what a game is opened with.
pub(in crate::game) fn opened_with(opening: Opening) -> [Row; 3] {
    [
        Row::Turned("WORLD", opening.world.name().to_uppercase()),
        Row::Turned("DIFFICULTY", opening.difficulty.name().to_uppercase()),
        Row::Turned("MODE", opening.mode.name().to_uppercase()),
    ]
}

/// The row for how many times as fast bots' turns go by.
pub(in crate::game) fn speed(times: u32) -> Row {
    Row::Turned("BOT SPEED", format!("{times}X"))
}

/// `at` moved by `by`, round and round inside `0..count`.
pub(in crate::game) fn turned(at: usize, by: i32, count: usize) -> usize {
    (at as i64 + i64::from(by)).rem_euclid(count as i64) as usize
}

pub(in crate::game) fn install(app: &mut App) {
    app.init_resource::<Settings>();
    lasting::install(app);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_turns_round_both_ways() {
        assert_eq!(
            [turned(0, -1, 3), turned(2, 1, 3), turned(1, 0, 3)],
            [2, 0, 1]
        );
    }
}
