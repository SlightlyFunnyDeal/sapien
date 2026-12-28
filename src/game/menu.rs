//! The screens before a game: the title, then the choice of a suit and of a
//! race, or the room where people wait for a game on a server. The game waits behind
//! them, and starts once both are chosen.

use std::time::Duration;

use bevy_app::App;
use bevy_ecs::prelude::{Res, ResMut, Resource};
use bevy_ecs::system::SystemParam;
use bevy_time::Time;
use plurimus::bevy_input::ButtonInput;
use plurimus::bevy_input::keyboard::KeyCode;
use plurimus::input::InputCapabilities;

use super::cue::Sound;
use super::input::{axes, is_choice};
use super::intro::Intro;
use super::lounge::{self, Line};
use super::manual::{self, Page};
use super::online::{self, Online};
use super::pause::Open;
use super::play::Play;
use super::save::{Desk, Waiting};
use super::settings::{self, Settings, turned};
use super::title::FILL;
use crate::sim::{Cat, Race, Rules, Suit};

/// A row of the title's menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::game) enum Entry {
    /// Go on with the game that waits.
    Continue,
    Start,
    /// Play with others, on a server.
    Online,
    Manual,
    Settings,
    Exit,
}

/// The rows of the title's menu, if a game waits and if there is a way to a server.
/// Leaving a page only loads it again, so a browser has no row for it.
pub(in crate::game) fn entries(is_waiting: bool, is_online: bool) -> Vec<Entry> {
    let all = [
        (Entry::Continue, is_waiting),
        (Entry::Start, true),
        (Entry::Online, is_online),
        (Entry::Manual, true),
        (Entry::Settings, true),
        (Entry::Exit, cfg!(not(target_arch = "wasm32"))),
    ];
    let there = all.into_iter().filter(|(_, is_there)| *is_there);
    there.map(|(entry, _)| entry).collect()
}

impl Entry {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Continue => "CONTINUE",
            Self::Start => "START",
            Self::Online => "ONLINE",
            Self::Manual => "MANUAL",
            Self::Settings => "SETTINGS",
            Self::Exit => "EXIT",
        }
    }
}

/// Which screen before the game is up, if one is.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::game) enum Menu {
    /// How the cats came to run things.
    Intro,
    /// The title, and which of its rows is marked.
    Title(Entry),
    /// The suit under the box.
    Suit(Suit),
    /// The cat so far: its suit, and the race under the box.
    Race(Cat),
    /// The room where people wait for a game on a server to begin: which row is marked,
    /// and the player's cat.
    Lounge(Line, Cat),
    Playing,
}

impl Default for Menu {
    fn default() -> Self {
        Self::title(false)
    }
}

impl Menu {
    /// The title with its first row marked.
    pub const fn title(is_waiting: bool) -> Self {
        Self::Title(if is_waiting {
            Entry::Continue
        } else {
            Entry::Start
        })
    }

    /// The suit the screen is in, if somebody's is up: the one chosen or under the box.
    pub const fn suit(self) -> Option<Suit> {
        match self {
            Self::Suit(suit) => Some(suit),
            Self::Race(cat) | Self::Lounge(_, cat) => Some(cat.suit),
            Self::Title(_) => Some(Suit::Red),
            Self::Intro | Self::Playing => None,
        }
    }
}

/// How long the title has been up, for its letters and its parade.
#[derive(Resource, Debug, Default)]
pub(in crate::game) struct Shown(pub Duration);

impl Shown {
    /// The same in ticks, which the title's pictures move by.
    pub const fn ticks(&self) -> u64 {
        (self.0.as_millis() / 50) as u64
    }

    /// Whether the name has filled in, and the menu under the parade shows.
    pub const fn is_filled(&self) -> bool {
        self.ticks() >= FILL
    }
}

/// Whether a game is being played, and no screen is in front of it.
pub(in crate::game) fn playing(menu: Res<Menu>) -> bool {
    *menu == Menu::Playing
}

/// The screen after a press on this one: the arrows move the mark over `rows` or
/// the box, Space or Enter goes on with what is in the box, and Esc goes back.
pub(in crate::game) fn choose(menu: Menu, key: KeyCode, rows: &[Entry]) -> Menu {
    let (x, y) = axes(key).unwrap_or_default();
    match menu {
        Menu::Title(entry) => {
            let at = rows.iter().position(|row| *row == entry).unwrap_or(0);
            Menu::Title(rows[turned(at, y, rows.len())])
        }
        Menu::Suit(_) if key == KeyCode::Escape => Menu::default(),
        Menu::Suit(suit) if is_choice(key) => Menu::Race(Cat {
            suit,
            race: Race::default(),
        }),
        Menu::Suit(suit) => Menu::Suit(Suit::ALL[moved(suit as usize, x, 4)]),
        Menu::Race(cat) if key == KeyCode::Escape => Menu::Suit(cat.suit),
        Menu::Race(_) if is_choice(key) => Menu::Playing,
        Menu::Race(cat) => {
            let at = cat.race as usize;
            let (column, row) = (moved(at % 3, x, 3), moved(at / 3, y, 3));
            Menu::Race(Cat {
                race: Race::ALL[row * 3 + column],
                ..cat
            })
        }
        Menu::Intro | Menu::Lounge(..) | Menu::Playing => menu,
    }
}

/// `at` moved by `by`, kept inside `0..count`.
pub(in crate::game) fn moved(at: usize, by: i32, count: usize) -> usize {
    at.saturating_add_signed(by as isize).min(count - 1)
}

/// Moves through the screens before a game, and starts it with the cat and
/// the settings chosen, or goes on with the one that waits, held until its player is
/// ready. Returns whether the title's way out was chosen. Its arrows wait until its rows
/// show, and on every screen `m` changes what is heard.
pub(in crate::game) fn read(
    (menu, open): (&mut Menu, &mut Open),
    (play, desk): (&mut Play, &mut Desk),
    (settings, sound, shown): (&Settings, &mut Sound, &Shown),
    key: KeyCode,
) -> bool {
    if key == KeyCode::KeyM {
        sound.turn(1);
    }
    match *menu {
        Menu::Intro => *menu = desk.intro.press(key),
        Menu::Title(entry) if is_choice(key) => match entry {
            Entry::Continue => {
                desk.take_up(play);
                (*menu, *open) = (Menu::Playing, Open::Pause(0));
            }
            Entry::Start => *menu = Menu::Suit(Suit::default()),
            Entry::Manual => {
                *open = Open::Manual {
                    page: Page::now(play, *menu),
                    under: None,
                };
            }
            Entry::Settings => *open = Open::Settings(0),
            Entry::Online => *open = Open::Online(desk.online.enter()),
            Entry::Exit => return true,
        },
        Menu::Title(_) if !shown.is_filled() => {}
        Menu::Lounge(..) => lounge::press(&mut desk.online, (menu, open), key),
        before => {
            *menu = choose(before, key, &desk.entries());
            if let (Menu::Race(cat), Menu::Playing) = (before, *menu) {
                play.dress(cat, *settings);
            }
        }
    }
    false
}

/// Counts how long the title has been up, or the room where people wait for a game on a
/// server. A look at the choices behind the title does not start it again, and the intro
/// and a game do.
pub(in crate::game) fn count(time: Res<Time>, menu: Res<Menu>, mut shown: ResMut<Shown>) {
    match *menu {
        Menu::Title(_) | Menu::Lounge(..) => shown.0 += time.delta(),
        Menu::Suit(_) | Menu::Race(_) => {}
        Menu::Intro | Menu::Playing => shown.0 = Duration::ZERO,
    }
}

/// What tells whether the terminal reports that a key came up. It is known to
/// only once one has.
#[derive(SystemParam)]
pub(in crate::game) struct Releases<'w> {
    capabilities: Res<'w, InputCapabilities>,
    keys: Res<'w, ButtonInput<KeyCode>>,
}

impl Releases<'_> {
    /// Whether none come. While the key that chose is down it is too early to
    /// say.
    pub fn are_missing(&self) -> bool {
        let is_choosing = self.keys.get_pressed().any(|key| is_choice(*key));
        !self.capabilities.key_release && !is_choosing
    }
}

/// The middle of the top line.
pub(in crate::game) const fn heading(menu: Menu) -> &'static str {
    match menu {
        Menu::Suit(_) => "CHOOSE YOUR SUIT",
        Menu::Race(_) => "CHOOSE YOUR RACE",
        Menu::Lounge(..) => "WAITING ROOM",
        Menu::Intro | Menu::Title(_) | Menu::Playing => "",
    }
}

/// What the title says about the game that waits while `entry` is marked, and a new one
/// `replaces` it or doesn't.
fn waits(waiting: &Waiting, entry: Entry, replaces: bool) -> String {
    match (waiting, entry) {
        (Waiting::Left(play), Entry::Continue) => {
            let (colony, worlds) = (&play.view().colony, play.rules().worlds);
            let when = match colony.round {
                0 => "before round 1".into(),
                round => format!("round {round} of {}", play.rules().rounds),
            };
            let nth = match worlds {
                1 => String::new(),
                _ => format!("world {} of {worlds}, ", play.view().journey.nth()),
            };
            let world = colony.world.name();
            format!("{world}, {nth}{when}. Someone is asleep in your chair.")
        }
        (Waiting::Left(_), Entry::Start) if replaces => {
            "A new game replaces the one that waits.".into()
        }
        (Waiting::Lost, _) => {
            "The game that waited is from another version, or damaged. It has been let go.".into()
        }
        _ => String::new(),
    }
}

/// What the title says of a game on `server` that goes on without the player.
pub(in crate::game) fn left(server: &str) -> String {
    format!("You left a game. A bot minds your chair on {server}.")
}

/// What whoever walks without key releases should know before they do. Every browser reports
/// them, so it names the page.
const NO_RELEASES: &str =
    "Walking is less exact here. Try Ghostty or slightlyfunnydeal.github.io/sapien.";

/// What the bottom line depends on before a game, beside the screen that is up.
#[derive(SystemParam)]
pub(in crate::game) struct Below<'w> {
    settings: Res<'w, Settings>,
    waiting: Res<'w, Waiting>,
    play: Res<'w, Play>,
    online: Res<'w, Online>,
    shown: Res<'w, Shown>,
    pub intro: Res<'w, Intro>,
    releases: Releases<'w>,
}

impl Below<'_> {
    /// The bottom line. On the title it is about the game that waits, once the menu
    /// shows, or the world or the mode marked in the settings. Without key releases the suit
    /// screen says so, before anyone walks.
    pub fn message(&self, menu: Menu, open: Open, rules: &Rules) -> String {
        match menu {
            Menu::Intro => {
                let (line, typed) = self.intro.line();
                line[..typed].into()
            }
            _ if let Open::Manual { page, .. } = open => manual::footer(page).into(),
            Menu::Title(_) if open == Open::Settings(settings::WORLD) => {
                manual::world(self.settings.world, rules)
            }
            Menu::Title(_) if open == Open::Settings(settings::MODE) => {
                manual::mode(self.settings.mode, rules)
            }
            Menu::Title(_) if let Open::Online(marked) = open => {
                self.online.about(marked, self.settings.mode).into()
            }
            Menu::Title(entry) if self.shown.is_filled() => {
                if entry == Entry::Online
                    && let Some(server) = self.online.left()
                {
                    return left(&server);
                }
                waits(&self.waiting, entry, !self.play.is_far())
            }
            Menu::Suit(_) if self.releases.are_missing() => NO_RELEASES.into(),
            Menu::Suit(_) => "Your suit is your colour on every screen.".into(),
            Menu::Race(cat) => manual::race(cat.race, &self.settings.opening().rules(rules)),
            Menu::Lounge(line, cat) => self.waiting(line, cat, rules),
            Menu::Title(_) | Menu::Playing => String::new(),
        }
    }

    /// The bottom line where people wait for a game on a server: what stands in its way,
    /// or more about what is marked, or whom it waits for.
    fn waiting(&self, line: Line, cat: Cat, rules: &Rules) -> String {
        let room = match self.online.room_now() {
            Ok(room) => room,
            Err(why) => return why,
        };
        match line {
            Line::Suit if self.releases.are_missing() => NO_RELEASES.into(),
            Line::Race => manual::race(cat.race, &room.opening.rules(rules)),
            Line::Mode => manual::mode(room.opening.mode, rules),
            Line::World => manual::world(room.opening.world, rules),
            _ => online::wait_for(room),
        }
    }
}

pub(in crate::game) fn install(app: &mut App) {
    app.init_resource::<Menu>();
    app.init_resource::<Shown>();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn space_or_enter_goes_on_and_esc_goes_back() {
        for go_on in [KeyCode::Space, KeyCode::Enter] {
            let mut menu = Menu::default();
            let mut press = |key| {
                menu = choose(menu, key, &entries(false, false));
                menu
            };
            assert_eq!(press(KeyCode::Escape), Menu::default());
            assert_eq!(press(KeyCode::ArrowRight), Menu::default());
            menu = Menu::Suit(Suit::Red);
            let mut press = |key| {
                menu = choose(menu, key, &entries(false, false));
                menu
            };
            assert_eq!(press(KeyCode::ArrowLeft), Menu::Suit(Suit::Red));
            press(KeyCode::KeyD);
            press(KeyCode::ArrowRight);
            assert_eq!(press(KeyCode::ArrowDown), Menu::Suit(Suit::Green));
            let cat = |race| {
                Menu::Race(Cat {
                    race,
                    suit: Suit::Green,
                })
            };
            assert_eq!(press(go_on), cat(Race::Orange));
            assert_eq!(press(KeyCode::ArrowDown), cat(Race::Void));
            assert_eq!(press(KeyCode::Escape), Menu::Suit(Suit::Green));
            press(go_on);
            for key in [KeyCode::ArrowDown, KeyCode::ArrowRight].repeat(3) {
                press(key);
            }
            assert_eq!(menu, cat(Race::Stray));
            let mut press = |key| {
                menu = choose(menu, key, &entries(false, false));
                menu
            };
            assert_eq!(press(go_on), Menu::Playing);
            assert_eq!(press(go_on), Menu::Playing);
        }
    }

    #[test]
    fn the_titles_mark_goes_round_and_round() {
        let mut menu = Menu::default();
        let mut marked = |key| {
            menu = choose(menu, key, &entries(false, false));
            menu
        };
        assert_eq!(marked(KeyCode::ArrowUp), Menu::Title(Entry::Exit));
        for entry in entries(false, false) {
            assert_eq!(marked(KeyCode::KeyS), Menu::Title(entry));
        }
    }
}
