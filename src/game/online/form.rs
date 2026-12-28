//! The box over the title that leads to games on servers: its rows, what is typed in
//! them and what they do.

use plurimus::bevy_input::keyboard::{Key, KeyCode, KeyboardInput};

use super::{Code, Left, Made, Online};
use crate::game::input::{axes, is_choice};
use crate::game::lounge::Line;
use crate::game::menu::Menu;
use crate::game::panel::Contents;
use crate::game::pause::Open;
use crate::game::rows::{Row, Rows};
use crate::game::settings::turned;
use crate::sim::Mode;

/// The longest address of a server, as names on the internet have it, and a port.
const ADDRESS: usize = 253 + 6;

/// A row of the box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::game) enum Field {
    /// What the player goes by, which is typed.
    Name,
    /// The server, which is typed.
    Server,
    /// Makes a game there.
    Create,
    /// Joins the one with the code that is typed here.
    Join,
    /// Finds one with whoever else wants one.
    Strangers,
    Back,
}

impl Field {
    const ALL: [Self; 6] = [
        Self::Name,
        Self::Server,
        Self::Create,
        Self::Join,
        Self::Strangers,
        Self::Back,
    ];

    pub(in crate::game) const fn is_typed(self) -> bool {
        matches!(self, Self::Name | Self::Server | Self::Join)
    }

    /// What the row is for, while the settings have this mode.
    const fn about(self, mode: Mode) -> &'static str {
        match self {
            Self::Name => "What the others are to call you. Without one you go by your suit.",
            Self::Server => {
                "Where the games are. A server notes your key and address for two weeks."
            }
            Self::Create => "A new game there. It has a code, for up to three others.",
            Self::Join => "The code of a game there: four letters, from whoever made it.",
            Self::Strangers if matches!(mode, Mode::Campaign) => {
                "A campaign with whoever else wants one. For a shorter game, change the mode."
            }
            Self::Strangers => {
                "A game with whoever else wants one, within a minute. You go by your suit there."
            }
            Self::Back => "",
        }
    }
}

impl Online {
    /// The row to mark as the box opens. It has the way back to a game that was left.
    pub(in crate::game) fn enter(&mut self) -> Field {
        self.wrong.clear();
        if let Some(Left { server, code }) = self.kept.left.clone() {
            (self.kept.server, self.kept.code) = (server, code.to_string());
            return Field::Join;
        }
        if self.kept.server.is_empty() {
            Field::Name
        } else {
            Field::Create
        }
    }

    /// What the box shows while this row is marked.
    pub(in crate::game) fn contents(&self, marked: Field) -> Contents {
        let kept = &self.kept;
        let all = vec![
            Row::Typed("NAME", kept.name.to_string()),
            Row::Typed("SERVER", kept.server.to_uppercase()),
            Row::Gap,
            Row::Deed("CREATE A GAME"),
            Row::Typed("JOIN", kept.code.clone()),
            Row::Deed("PLAY STRANGERS"),
            Row::Gap,
            Row::Deed("BACK"),
        ];
        Contents {
            heading: "ONLINE",
            rows: Rows {
                all,
                marked: marked as usize,
            },
        }
    }

    /// What the bottom line says while this row is marked.
    pub(in crate::game) fn about(&self, marked: Field, mode: Mode) -> &str {
        if self.wrong.is_empty() {
            marked.about(mode)
        } else {
            &self.wrong
        }
    }

    /// How much is typed in the box, and whether what was asked for can't be had.
    pub(in crate::game) fn typed(&self) -> (usize, bool) {
        let kept = &self.kept;
        let typed = kept.name.to_string().len() + kept.server.len() + kept.code.len();
        (typed, !self.wrong.is_empty())
    }

    /// Takes a pressed key while the box is open. In a row that is typed every letter is
    /// text, so only the arrows go to another. Of a held key's repeats only those that
    /// write or erase count.
    pub(in crate::game) fn press(
        &mut self,
        (menu, open): (&mut Menu, &mut Open),
        key: &KeyboardInput,
        made: Made,
    ) {
        let Open::Online(at) = *open else { return };
        let letter = match &key.logical_key {
            // No text here has a space in it.
            Key::Character(text) if at.is_typed() && !is_choice(key.key_code) => {
                text.chars().next()
            }
            _ => None,
        };
        if key.repeat && letter.is_none() && key.key_code != KeyCode::Backspace {
            return;
        }
        self.wrong.clear();
        let next = match (key.key_code, letter) {
            (KeyCode::Escape, _) => None,
            (KeyCode::Backspace, _) => {
                self.erase(at);
                Some(at)
            }
            (code, None) if is_choice(code) => self.go(at, (menu, made)),
            (_, Some(letter)) => {
                self.write(at, letter);
                Some(at)
            }
            (code, None) => {
                let (_, down) = axes(code).unwrap_or_default();
                Some(Field::ALL[turned(at as usize, down, Field::ALL.len())])
            }
        };
        *open = next.map_or(Open::Nothing, Open::Online);
    }

    /// Does what a row is for. Returns the row to go on to, or none if the box closes.
    fn go(&mut self, at: Field, (menu, made): (&mut Menu, Made)) -> Option<Field> {
        let (code, is_open) = match at {
            Field::Name => return Some(Field::Server),
            Field::Server => return Some(Field::Create),
            Field::Back => return None,
            Field::Create => (None, false),
            Field::Strangers => (None, true),
            Field::Join => match self.kept.code.parse::<Code>() {
                Ok(code) => (Some(code), false),
                Err(why) => {
                    self.wrong = format!("That is not one: {why}.");
                    return Some(at);
                }
            },
        };
        if !self.ask(code, is_open, made) {
            return Some(Field::Server);
        }
        *menu = Menu::Lounge(Line::default(), self.kept.cat);
        None
    }

    /// Puts a letter at the end of what is typed in a row, if it can be there.
    fn write(&mut self, at: Field, letter: char) {
        let kept = &mut self.kept;
        match at {
            Field::Name => {
                if let Ok(name) = format!("{}{letter}", kept.name).parse() {
                    kept.name = name;
                }
            }
            Field::Server if kept.server.len() < ADDRESS && is_in_address(letter) => {
                kept.server.push(letter.to_ascii_lowercase());
            }
            Field::Join if kept.code.len() < Code::LENGTH && letter.is_ascii_alphabetic() => {
                kept.code.push(letter.to_ascii_uppercase());
            }
            _ => {}
        }
    }

    fn erase(&mut self, at: Field) {
        let kept = &mut self.kept;
        match at {
            Field::Name => {
                let mut name = kept.name.to_string();
                name.pop();
                kept.name = name.parse().unwrap_or_default();
            }
            Field::Server => _ = kept.server.pop(),
            Field::Join => _ = kept.code.pop(),
            Field::Create | Field::Strangers | Field::Back => {}
        }
    }
}

/// Whether an address can have this letter in it, or a port after it.
pub(super) const fn is_in_address(letter: char) -> bool {
    letter.is_ascii_alphanumeric() || matches!(letter, '.' | '-' | '_' | ':' | '[' | ']')
}
