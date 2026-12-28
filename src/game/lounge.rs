//! Where people wait for a game on a server to begin: a room in which humans see to
//! their cats, and rows under it to choose a suit, a race and what the game is opened
//! with.

mod scene;
mod under;

#[cfg(test)]
pub(in crate::game) use scene::Picture;
pub(in crate::game) use scene::{cushion, over};
#[cfg(test)]
pub(in crate::game) use under::Text;

use bevy_app::{App, Startup};
use bevy_ecs::prelude::Res;
use bevy_ecs::schedule::{IntoScheduleConfigs, ScheduleConfigs};
use bevy_ecs::system::{ScheduleSystem, SystemParam};
use plurimus::bevy_input::keyboard::KeyCode;

use super::hud;
use super::input::{axes, is_choice};
use super::layout::{Layout, Screen};
use super::menu::{Entry, Menu, Shown};
use super::online::Online;
use super::online::form::Field;
use super::pause::Open;
use super::rows::{Row, Rows};
use super::settings::{opened_with, speed, turned};
use crate::host::{Choice, Waiting};

/// A row under the room.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(in crate::game) enum Line {
    #[default]
    Suit,
    Race,
    Ready,
    World,
    Difficulty,
    Mode,
    Speed,
    Begin,
}

impl Line {
    const ALL: [Self; 8] = [
        Self::Suit,
        Self::Race,
        Self::Ready,
        Self::World,
        Self::Difficulty,
        Self::Mode,
        Self::Speed,
        Self::Begin,
    ];

    /// The rows somebody in this room can mark. Only the first of the people there has
    /// those that are about the game, and a game with strangers begins by itself. Its mode is
    /// no row where there is only one it may have.
    fn of(room: &Waiting) -> Vec<Self> {
        let last = match (room.you, room.clock) {
            (0, None) => Self::Begin,
            (0, Some(_)) => Self::Speed,
            _ => Self::Ready,
        };
        let is_fixed = room.clock.is_some() && room.opening.mode.among_strangers().len() == 1;
        let mut lines = Self::ALL[..=last as usize].to_vec();
        lines.retain(|line| !(is_fixed && *line == Self::Mode));
        lines
    }

    /// The same row if they can mark it, and otherwise the last they can.
    pub fn within(self, room: &Waiting) -> Self {
        let lines = Self::of(room);
        let is_there = lines.contains(&self);
        if is_there {
            self
        } else {
            lines[lines.len() - 1]
        }
    }

    /// What the row changes, if it changes something.
    const fn choice(self) -> Option<Choice> {
        Some(match self {
            Self::Suit => Choice::Suit,
            Self::Race => Choice::Race,
            Self::Ready => Choice::Ready,
            Self::World => Choice::World,
            Self::Difficulty => Choice::Difficulty,
            Self::Mode => Choice::Mode,
            Self::Speed => Choice::Speed,
            Self::Begin => return None,
        })
    }
}

/// Takes a pressed key while the room is up. The way back is the box that led there.
pub(in crate::game) fn press(
    online: &mut Online,
    (menu, open): (&mut Menu, &mut Open),
    key: KeyCode,
) {
    let Menu::Lounge(line, cat) = *menu else {
        return;
    };
    let is_choice = is_choice(key);
    if key == KeyCode::Escape || is_choice && online.is_denied() {
        let way_back = if online.is_open() {
            Field::Strangers
        } else {
            Field::Join
        };
        online.leave();
        (*menu, *open) = (Menu::Title(Entry::Online), Open::Online(way_back));
        return;
    }
    let Some(room) = online.room() else { return };
    let lines = Line::of(room);
    let (x, y) = axes(key).unwrap_or_default();
    let at = lines.iter().position(|it| *it == line).unwrap_or(0);
    *menu = Menu::Lounge(lines[turned(at, y, lines.len())], cat);
    match line.choice() {
        Some(what) if is_choice || x != 0 => online.choose(what, x < 0),
        None if is_choice => online.begin(),
        _ => {}
    }
}

/// What the room shows, so it is only drawn again when that changes.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Scene {
    layout: Layout,
    room: Waiting,
    line: Line,
    /// How many times everybody has moved.
    beat: u64,
}

/// How many ticks pass between two moves.
const BEAT: u64 = 12;

#[derive(SystemParam)]
struct Now<'w> {
    menu: Res<'w, Menu>,
    online: Res<'w, Online>,
    shown: Res<'w, Shown>,
    screen: Res<'w, Screen>,
}

impl Now<'_> {
    /// The room, once the server has told of it.
    fn scene(&self) -> Option<Scene> {
        let Menu::Lounge(line, _) = *self.menu else {
            return None;
        };
        Some(Scene {
            layout: self.screen.0?,
            room: self.online.room()?.clone(),
            line,
            beat: self.shown.ticks() / BEAT,
        })
    }
}

/// The rows under the room for whoever is told of it.
fn rows(room: &Waiting, marked: Line) -> Rows {
    let own = &room.people[usize::from(room.you)];
    let is_ready = if own.is_ready { "YES" } else { "NO" };
    let mut all = vec![
        Row::Turned("SUIT", own.cat.suit.name().to_uppercase()),
        Row::Turned("RACE", own.cat.race.name().to_uppercase()),
        Row::Turned("READY", is_ready.into()),
        Row::Gap,
    ];
    all.extend(opened_with(room.opening));
    all.push(speed(if room.is_quick { 2 } else { 1 }));
    if Line::of(room).contains(&Line::Begin) {
        all.extend([Row::Gap, Row::Deed("BEGIN")]);
    }
    Rows {
        all,
        marked: marked as usize,
    }
}

/// Everything that draws the room.
pub(in crate::game) fn draw() -> ScheduleConfigs<ScheduleSystem> {
    (scene::draw, under::draw).into_configs()
}

pub(in crate::game) fn install(app: &mut App) {
    app.add_systems(Startup, (scene::spawn, under::spawn.after(hud::spawn)));
}
