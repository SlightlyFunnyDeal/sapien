//! What lies over a screen and holds it: the pause box, on Esc in a game, the
//! manual, on `?`, and from the title the settings and the way to games on servers.

use bevy_app::App;
use bevy_ecs::prelude::{MessageReader, Res, ResMut, Resource};
use plurimus::bevy_input::ButtonState;
use plurimus::bevy_input::keyboard::{Key, KeyCode, KeyboardFocusLost, KeyboardInput};

use super::input::{axes, is_choice};
use super::layout::Screen;
use super::manual::Page;
use super::menu::Menu;
use super::online::form::Field;
use super::play::Play;
use super::settings::{self, turned};

/// What is open over the game, or over the screens before one. While
/// something is, no key reaches anything under it, and no tick passes unless the game is
/// far away.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(in crate::game) enum Open {
    #[default]
    Nothing,
    /// The pause box, and which of its rows is chosen.
    Pause(usize),
    /// The manual, what it is open at, and the row of the pause box to go back to if that
    /// is under it.
    Manual { page: Page, under: Option<usize> },
    /// The settings' box, and which of its rows is chosen.
    Settings(usize),
    /// The box that leads to games on servers, and which of its rows is marked.
    Online(Field),
}

/// A row of the pause box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::game) enum Row {
    Continue,
    Manual,
    /// Whether others are heard, in a game with some.
    Phrases,
    Title,
    Exit,
}

impl Row {
    pub const fn name(self, is_muted: bool) -> &'static str {
        match self {
            Self::Continue => "Continue",
            Self::Manual => "Manual",
            Self::Phrases if is_muted => "Phrases: off",
            Self::Phrases => "Phrases: on",
            Self::Title => "Back to title",
            Self::Exit => "Exit",
        }
    }
}

/// The rows of the box. Like the title's menu it has no way out in a browser.
pub(in crate::game) fn rows(play: &Play) -> Vec<Row> {
    let mut rows = vec![Row::Continue, Row::Manual];
    if play.code().is_some() {
        rows.push(Row::Phrases);
    }
    rows.push(Row::Title);
    if cfg!(not(target_arch = "wasm32")) {
        rows.push(Row::Exit);
    }
    rows
}

impl Open {
    pub fn is_open(self) -> bool {
        self != Self::Nothing
    }

    /// Whether something is open and the game waits for it. One far away doesn't.
    pub fn holds(self, play: &Play) -> bool {
        self.is_open() && !play.is_far()
    }

    /// Takes a key, and returns whether it was meant for what is open, or
    /// opened something, and the row it chose. Only a first press does
    /// anything. The manual opens at what `play` and `menu` are doing, but not over the
    /// intro, and the pause box only in a game, but not in one on a server from which nothing more comes.
    pub fn read(&mut self, key: &KeyboardInput, play: &Play, menu: Menu) -> (bool, Option<Row>) {
        if key.repeat || key.state != ButtonState::Pressed {
            return (self.is_open(), None);
        }
        // A terminal names no key for `?`, only the character.
        let is_help = matches!(&key.logical_key, Key::Character(text) if text == "?");
        let (across, down) = axes(key.key_code).unwrap_or_default();
        let manual = |under| Self::Manual {
            page: Page::now(play, menu),
            under,
        };
        let is_finished = play.is_far() && play.is_finished();
        *self = match (*self, key.key_code) {
            (Self::Nothing, _) if is_help && menu != Menu::Intro => manual(None),
            (Self::Nothing, KeyCode::Escape) if menu == Menu::Playing && !is_finished => {
                Self::Pause(0)
            }
            (Self::Nothing, _) => return (false, None),
            // What its keys do is up to what is typed in it.
            (Self::Online(_), _) => return (true, None),
            (Self::Pause(_) | Self::Settings(_), KeyCode::Escape) => Self::Nothing,
            (Self::Pause(at), _) if is_help => manual(Some(at)),
            (Self::Pause(at), code) if is_choice(code) => {
                let row = rows(play)[at];
                *self = match row {
                    Row::Manual => manual(Some(at)),
                    Row::Phrases => Self::Pause(at),
                    _ => Self::Nothing,
                };
                return (true, Some(row));
            }
            (Self::Pause(at), _) => Self::Pause(turned(at, down, rows(play).len())),
            (Self::Settings(settings::BACK), code) if is_choice(code) => Self::Nothing,
            (Self::Settings(at), _) => Self::Settings(turned(at, down, settings::BACK + 1)),
            (Self::Manual { under, .. }, code) if is_help || code == KeyCode::Escape => {
                under.map_or(Self::Nothing, Self::Pause)
            }
            (Self::Manual { page, under }, code) if is_choice(code) => Self::Manual {
                page: page.chosen(),
                under,
            },
            (Self::Manual { page, under }, _) => Self::Manual {
                page: page.turned(across).marked(down),
                under,
            },
        };
        (true, None)
    }
}

/// Opens the pause box when the window loses focus during a game, unless
/// something holds it already or nothing can.
pub(in crate::game) fn on_focus_lost(
    mut lost: MessageReader<KeyboardFocusLost>,
    (menu, play): (Res<Menu>, Res<Play>),
    mut open: ResMut<Open>,
) {
    let can_hold = *menu == Menu::Playing && !play.is_far();
    if lost.read().count() > 0 && can_hold && !open.is_open() {
        *open = Open::Pause(0);
    }
}

/// Whether the game hears the keys: nothing lies over it, and the window is large enough
/// to play in.
pub(in crate::game) fn hears(open: Res<Open>, screen: Res<Screen>) -> bool {
    !open.is_open() && screen.0.is_some()
}

/// Whether ticks pass. A game that is here waits for its player.
pub(in crate::game) fn goes_on(play: Res<Play>, open: Res<Open>, screen: Res<Screen>) -> bool {
    play.is_far() || hears(open, screen)
}

pub(in crate::game) fn install(app: &mut App) {
    app.init_resource::<Open>();
}
