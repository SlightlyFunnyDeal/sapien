//! Cues for what the rules do not report: the menus, walking, and a phase or a
//! turn that starts. Each frame is compared with the one before.

#[cfg(test)]
mod tests;

use std::array;
use std::cmp::Ordering;

use bevy_ecs::prelude::{Local, MessageWriter, Res};

use super::cue::{Awake, Cue, Effect, Sound, each_once};
use super::intro::{Intro, Told};
use super::layout::Screen;
use super::look::Look;
use super::manual::Page;
use super::menu::Menu;
use super::online::Online;
use super::pause::Open;
use super::play::{Play, SEAT};
use super::settings::Settings;
use super::walkers::STRIDE_TICKS;
use crate::host::Waiting;
use crate::sim::{Hands, Opening, Phase, PlotId, Race, SEATS, SeatId, Stage, Suit};

/// How loud and how high steps are out on the map, beside those in the base.
const OUTSIDE: f32 = 0.7;
/// How high every other step is beside the rest.
const OTHER_PAW: f32 = 0.8;
/// How loud the intro types.
const TYPING: f32 = 0.5;

/// What can be heard to change.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::game) struct Seen {
    menu: Menu,
    /// How far the intro is, while it is told.
    told: Option<Told>,
    /// How many worlds of the game are done.
    worlds: usize,
    open: Open,
    settings: Settings,
    speed: u32,
    sound: Sound,
    is_muted: bool,
    /// How much is typed in the box for games on servers, and whether what was asked for
    /// there can't be had, while it is open.
    typed: Option<(usize, bool)>,
    room: Option<Room>,
    /// The player's box in a land rush, and the one that looks round the map.
    cursor: Option<PlotId>,
    look: Option<PlotId>,
    scene: Scene,
}

/// What can be heard of the people who wait for a game on a server: what is chosen for
/// it, and each one's suit and whether they are ready.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Room {
    opening: Opening,
    is_quick: bool,
    people: [Option<(Suit, bool)>; SEATS],
}

impl Room {
    fn of(waiting: &Waiting) -> Self {
        let sitter = |at| waiting.people.get(at);
        Self {
            opening: waiting.opening,
            is_quick: waiting.is_quick,
            people: array::from_fn(|at| sitter(at).map(|it| (it.cat.suit, it.is_ready))),
        }
    }
}

/// What of the rules' phase can be heard.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Scene {
    Rush,
    Bidding,
    Turn(Stroll),
    Other,
}

/// A cat on its turn or its hunt.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Stroll {
    seat: SeatId,
    race: Race,
    is_in_port: bool,
    has_human: bool,
    /// How many half strides the clock is into the game, while the cat walks
    /// slowly enough to hear each.
    beat: Option<u64>,
}

fn scene(play: &Play) -> Scene {
    match &play.view().phase {
        Phase::LandRush(_) => Scene::Rush,
        Phase::Auction(market) if matches!(market.stage, Stage::Auction(_)) => Scene::Bidding,
        phase => play.walker().map_or(Scene::Other, |walker| {
            let is_walking = walker.step != (0, 0);
            Scene::Turn(Stroll {
                seat: walker.seat,
                race: play.cat(walker.seat).race,
                is_in_port: walker.is_in_port,
                has_human: matches!(phase, Phase::Turn(turn) if matches!(turn.hands, Hands::Human { .. })),
                beat: (is_walking && !play.is_rushed())
                    .then_some(play.view().tick / (STRIDE_TICKS / 2)),
            })
        }),
    }
}

/// The cues for everything that differs between two frames.
fn changes(before: &Seen, now: &Seen) -> Vec<Cue> {
    let mut cues = menu_changes(before.menu, now.menu);
    // The next game with the same people has begun over the standings of the last.
    if [before.menu, now.menu] == [Menu::Playing; 2] && now.worlds < before.worlds {
        cues.push(Cue::new(Effect::Launch));
    }
    // What opens or closes with the screen behind it makes no sound of its own.
    if cues.is_empty() {
        cues.extend(open_changes(before.open, now.open));
    }
    cues.extend(intro_changes(before.told, now.told));
    cues.extend(scene_changes(before.scene, now.scene));
    cues.extend(room_changes(before.room, now.room));
    let is_hop = matches!((before.cursor, now.cursor), (Some(from), Some(to)) if from != to);
    let settings = |seen: &Seen| (seen.settings, seen.speed, seen.sound, seen.is_muted);
    let typed = before.typed.zip(now.typed);
    let is_moved = settings(before) != settings(now)
        || typed.is_some_and(|(before, now)| before.0 != now.0)
        || is_hop
        || now.look.is_some() && now.look != before.look;
    if is_moved {
        cues.push(Cue::new(Effect::Move));
    }
    if typed.is_some_and(|(before, now)| now.1 && !before.1) {
        cues.push(Cue::new(Effect::Refuse(Race::default())));
    }
    cues
}

fn menu_changes(before: Menu, now: Menu) -> Vec<Cue> {
    let effects = match (before, now) {
        (Menu::Title(_), Menu::Suit(_)) | (Menu::Race(_) | Menu::Lounge(..), Menu::Playing) => {
            vec![Effect::Launch]
        }
        (Menu::Title(before), Menu::Title(now)) if before != now => vec![Effect::Move],
        (Menu::Suit(_), Menu::Race(cat)) => vec![Effect::Choose, Effect::Call(cat.race)],
        (Menu::Suit(before), Menu::Suit(now)) if before != now => vec![Effect::Move],
        (Menu::Race(before), Menu::Race(now)) if before != now => vec![Effect::Call(now.race)],
        (Menu::Title(_) | Menu::Playing, Menu::Lounge(..)) => vec![Effect::Choose],
        (Menu::Lounge(_, was), Menu::Lounge(_, is)) if was.race != is.race => {
            vec![Effect::Call(is.race)]
        }
        (Menu::Lounge(before, _), Menu::Lounge(now, _)) if before != now => vec![Effect::Move],
        (Menu::Playing | Menu::Suit(_) | Menu::Lounge(..), Menu::Title(_))
        | (Menu::Race(_), Menu::Suit(_)) => vec![Effect::Back],
        _ => Vec::new(),
    };
    effects.into_iter().map(Cue::new).collect()
}

/// The cues for what the intro has typed, stamped or let out of its box.
fn intro_changes(before: Option<Told>, now: Option<Told>) -> Vec<Cue> {
    let Some((before, now)) = before.zip(now) else {
        return Vec::new();
    };
    let is_typed = now.taps > before.taps;
    let typing = is_typed.then(|| Cue {
        volume: TYPING,
        ..Cue::new(Effect::Type)
    });
    let is_new = (now.shot, now.step) != (before.shot, before.step);
    let made = now.effect().filter(|_| is_new).map(Cue::new);
    typing.into_iter().chain(made).collect()
}

fn open_changes(before: Open, now: Open) -> Option<Cue> {
    let effect = match (before, now) {
        _ if before == now => return None,
        (Open::Pause(_), Open::Pause(_))
        | (Open::Settings(_), Open::Settings(_))
        | (Open::Online(_), Open::Online(_)) => Effect::Move,
        (Open::Manual { page: before, .. }, Open::Manual { page: now, .. }) => {
            match (before, now) {
                (Page::Contents(_), Page::Contents(_)) => Effect::Move,
                _ => Effect::Page,
            }
        }
        (Open::Nothing, _) | (Open::Pause(_), Open::Manual { .. }) => Effect::Choose,
        _ => Effect::Back,
    };
    Some(Cue::new(effect))
}

/// The cue where people wait for a game on a server: somebody came or went, got ready
/// or lay down again, or changed a suit or the game.
fn room_changes(before: Option<Room>, now: Option<Room>) -> Option<Cue> {
    let now = now?;
    let count = |room: Room| {
        let people = room.people.iter().flatten();
        let ready = people.clone().filter(|(_, is_ready)| *is_ready);
        (people.count(), ready.count())
    };
    let (were, were_ready) = before.map_or((0, 0), count);
    let (are, are_ready) = count(now);
    let effect = match (are.cmp(&were), are_ready.cmp(&were_ready)) {
        (Ordering::Greater, _) => Effect::GoIn,
        (Ordering::Less, _) => Effect::GoOut,
        (_, Ordering::Greater) => Effect::Choose,
        (_, Ordering::Less) => Effect::Back,
        _ if before != Some(now) => Effect::Move,
        _ => return None,
    };
    Some(Cue::new(effect))
}

fn scene_changes(before: Scene, now: Scene) -> Option<Cue> {
    match (before, now) {
        (Scene::Rush, Scene::Rush) | (Scene::Bidding, Scene::Bidding) | (_, Scene::Other) => None,
        (_, Scene::Rush) => Some(Cue::new(Effect::Rush)),
        (_, Scene::Bidding) => Some(Cue::new(Effect::Bell)),
        (Scene::Turn(before), Scene::Turn(now)) if before.seat == now.seat => walk(before, now),
        (_, Scene::Turn(now)) => Some(Cue::by(now.seat, Effect::Call(now.race))),
    }
}

/// The cue for a cat that goes in or out, or whose paw or whose human's boot
/// comes down. A stride is two beats, and the human takes one for the cat's
/// two.
fn walk(before: Stroll, now: Stroll) -> Option<Cue> {
    if before.is_in_port != now.is_in_port {
        let way = if now.is_in_port {
            Effect::GoIn
        } else {
            Effect::GoOut
        };
        return Some(Cue::by(now.seat, way));
    }
    let beat = now.beat.filter(|_| now.beat != before.beat)?;
    let (effect, pitch) = match beat % 4 {
        0 => (Effect::Step, 1.0),
        2 => (Effect::Step, OTHER_PAW),
        1 if now.has_human => (Effect::Boot, 1.0),
        _ => return None,
    };
    let place = if now.is_in_port { 1.0 } else { OUTSIDE };
    let step = Cue::by(now.seat, effect).pitched(pitch * place);
    Some(Cue {
        volume: step.volume * place,
        ..step
    })
}

/// Gives a cue for each thing that changed since the last frame, unless the
/// sound is off or the window too small to show it.
pub(in crate::game) fn notice(
    (play, look, online): (Res<Play>, Res<Look>, Res<Online>),
    (menu, intro, open, settings): (Res<Menu>, Res<Intro>, Res<Open>, Res<Settings>),
    (sound, awake, screen): (Res<Sound>, Res<Awake>, Res<Screen>),
    mut seen: Local<Option<Seen>>,
    mut cues: MessageWriter<Cue>,
) {
    let now = Seen {
        menu: *menu,
        told: (*menu == Menu::Intro).then(|| intro.told()),
        worlds: play.view().journey.done.len(),
        open: *open,
        settings: *settings,
        speed: play.speed,
        sound: *sound,
        is_muted: online.is_muted(),
        typed: matches!(*open, Open::Online(_)).then(|| online.typed()),
        room: online.room().map(Room::of),
        cursor: play.cursor(SEAT),
        look: look.plot(),
        scene: scene(&play),
    };
    let before = seen.replace(now);
    let is_heard = *sound != Sound::Off && awake.0 && screen.0.is_some();
    if let Some(before) = before.filter(|_| is_heard) {
        cues.write_batch(each_once(changes(&before, &now)));
    }
}
