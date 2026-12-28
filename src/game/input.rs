//! Keys: which walking keys are held, the direction they add up to, and
//! quitting.

use std::time::Duration;

use bevy_app::{App, AppExit};
use bevy_ecs::prelude::{MessageReader, MessageWriter, Res, ResMut, Resource};
use bevy_time::Time;
use plurimus::bevy_input::ButtonState;
use plurimus::bevy_input::keyboard::{KeyCode, KeyboardInput};
use plurimus::input::{HeldModifiers, InputCapabilities};

use super::cue::Sound;
use super::look::{self, Look};
use super::menu::{self, Entry, Menu, Shown};
use super::online::form::Field;
use super::pause::{Open, Row};
use super::phrases;
use super::play::Play;
use super::save::Desk;
use super::settings::Settings;
use crate::sim::{Direction, Input, Phase};

/// The walking keys held down, oldest first, and the direction last sent to
/// the rules.
#[derive(Resource, Debug, Default)]
pub(in crate::game) struct HeldWalkKeys {
    keys: Vec<KeyCode>,
    sent: Option<Direction>,
    /// What was asked for this frame with a key other than those.
    asks: Vec<Input>,
    /// Presses this frame that each move one plot, and the last such key with
    /// the time it counted at.
    hops: Vec<Direction>,
    hopped: Option<(KeyCode, Duration)>,
    /// The last key that went down, and when.
    pressed: Option<(KeyCode, Duration)>,
}

/// The least time between two hops of one key. A held key repeats far faster
/// than a finger taps, and would run across the map. The rules' ticks would not
/// do, as they go by faster in a bot's turn.
const HOP: Duration = Duration::from_millis(150);

/// A held key repeats no sooner than this after it went down.
const REPEAT: Duration = Duration::from_millis(150);

impl HeldWalkKeys {
    /// Notes a press. A repeat of a held key changes nothing, and one after a
    /// release the terminal never sent puts the key back.
    pub fn press(&mut self, key: KeyCode) {
        if axes(key).is_some() && !self.keys.contains(&key) {
            self.keys.push(key);
        }
    }

    pub fn release(&mut self, key: KeyCode) {
        self.keys.retain(|held| *held != key);
    }

    /// `key`, as a press where it is called a repeat but comes too soon to be one. In a
    /// terminal that has sent no repeat yet, plurimus takes a key that comes up and goes
    /// down again within a frame for a held one.
    fn tapped(&mut self, key: &KeyboardInput, now: Duration) -> KeyboardInput {
        let mut key = key.clone();
        let is_soon = |(last, at): (KeyCode, Duration)| last == key.key_code && now < at + REPEAT;
        if key.repeat {
            key.repeat = !self.pressed.is_some_and(is_soon);
        } else if key.state == ButtonState::Pressed {
            self.pressed = Some((key.key_code, now));
        }
        key
    }

    /// The way a press moves one plot, unless it only repeats the last. Without releases a
    /// held key's repeats look like presses.
    fn hop(&mut self, (key, now, has_releases): Pressed) -> Option<Direction> {
        let is_tap = has_releases && !key.repeat;
        let is_soon = |(last, at): (KeyCode, Duration)| last == key.key_code && now < at + HOP;
        let (x, y) = axes(key.key_code).filter(|_| is_tap || !self.hopped.is_some_and(is_soon))?;
        self.hopped = Some((key.key_code, now));
        Direction::from_axes(x, y)
    }

    /// Notes a key that does something where the cat is. Without releases a key
    /// counts as held for a while after it came up, and the cat would walk past
    /// what it acts on.
    fn ask(&mut self, key: KeyCode, has_releases: bool) {
        let Some(input) = asked(key) else {
            return;
        };
        self.asks.push(input);
        if !has_releases {
            self.keys.clear();
        }
    }

    /// The direction the held keys add up to: the newest key on each axis
    /// sets that axis, and two axes make a diagonal.
    pub fn direction(&self) -> Option<Direction> {
        let (mut x, mut y) = (0, 0);
        for (key_x, key_y) in self.keys.iter().filter_map(|key| axes(*key)) {
            if key_x != 0 {
                x = key_x;
            }
            if key_y != 0 {
                y = key_y;
            }
        }
        Direction::from_axes(x, y)
    }
}

/// The axis a walking key pushes along, x growing rightward and y downward.
pub(in crate::game) const fn axes(key: KeyCode) -> Option<(i32, i32)> {
    match key {
        KeyCode::ArrowUp | KeyCode::KeyW => Some((0, -1)),
        KeyCode::ArrowDown | KeyCode::KeyS => Some((0, 1)),
        KeyCode::ArrowLeft | KeyCode::KeyA => Some((-1, 0)),
        KeyCode::ArrowRight | KeyCode::KeyD => Some((1, 0)),
        _ => None,
    }
}

/// Whether a key chooses what is marked in a menu.
pub(in crate::game) const fn is_choice(key: KeyCode) -> bool {
    matches!(key, KeyCode::Space | KeyCode::Enter)
}

/// What a key asks of the rules, beside the walking keys.
const fn asked(key: KeyCode) -> Option<Input> {
    match key {
        KeyCode::Space => Some(Input::Act),
        KeyCode::KeyO => Some(Input::Overwork),
        KeyCode::KeyI => Some(Input::Inspect),
        KeyCode::KeyX => Some(Input::Incite),
        _ => None,
    }
}

/// A pressed key, when that was, and whether the terminal says when one comes up.
type Pressed<'a> = (&'a KeyboardInput, Duration, bool);

/// Reads every key. `Ctrl+C` quits, whatever is on screen. What lies over the game takes
/// the keys while it is there, and before a game the menu does. In a game the walking
/// keys are held, or look round while they are free for that, `f` changes the speed of the bots'
/// turns, `m` turns off the music and then all sound, `o` overworks, `i` inspects and `x`
/// incites, and Space acts. After the last round Space shows how the humans did, and then
/// goes back to the title, or on a server to where people wait for another game or to the
/// box that finds one. One the server has closed is left with Space or Esc.
pub(in crate::game) fn read_keys(
    (mut keys, mut held): (MessageReader<KeyboardInput>, ResMut<HeldWalkKeys>),
    (modifiers, capabilities, time): (HeldModifiers, Res<InputCapabilities>, Res<Time>),
    (mut play, mut look, mut desk): (ResMut<Play>, ResMut<Look>, Desk),
    (mut exit, mut menu, shown): (MessageWriter<AppExit>, ResMut<Menu>, Res<Shown>),
    (mut sound, mut settings, mut open): (ResMut<Sound>, ResMut<Settings>, ResMut<Open>),
) {
    // What the game did not hear in the last frame is not for this one.
    held.asks.clear();
    held.hops.clear();
    for key in keys.read() {
        let key = &held.tapped(key, time.elapsed());
        let is_pressed = key.state == ButtonState::Pressed;
        if !is_pressed {
            held.release(key.key_code);
        }
        let (is_taken, chosen) = open.read(key, &play, *menu);
        let is_break = is_pressed && key.key_code == KeyCode::KeyC && modifiers.get().ctrl;
        if is_break || chosen == Some(Row::Exit) {
            exit.write(AppExit::Success);
            continue;
        }
        let screens = (&mut *play, &mut desk, &mut *menu, &mut *open);
        match chosen {
            Some(Row::Phrases) => desk.online.mute(),
            Some(Row::Title) => leave(screens, &mut held, &mut look, false),
            _ => {}
        }
        // A menu goes by first presses: a held key's repeats do nothing in it.
        let first = (is_pressed && !key.repeat).then_some(key.key_code);
        if is_taken {
            first.inspect(|key| settings.turn(*open, *key, (&mut play, &mut sound)));
            if is_pressed {
                let screens = (menu.as_mut(), open.as_mut());
                desk.online.press(screens, key, play.made(*settings));
            }
            continue;
        }
        if *menu != Menu::Playing {
            let phrase = first.and_then(|_| phrases::on(&key.logical_key));
            phrase.inspect(|phrase| desk.online.speak(*phrase));
            let screens = (menu.as_mut(), open.as_mut());
            let state = (&*settings, &mut *sound, &*shown);
            if first.is_some_and(|key| menu::read(screens, (&mut play, &mut desk), state, key)) {
                exit.write(AppExit::Success);
            }
            continue;
        }
        let pressed = (key, time.elapsed(), capabilities.key_release);
        if is_pressed && press((&mut held, &mut look), &mut play, &mut sound, pressed) {
            let is_staying = key.key_code == KeyCode::Space;
            let screens = (&mut *play, &mut desk, &mut *menu, &mut *open);
            leave(screens, &mut held, &mut look, is_staying);
        }
    }
}

/// Takes a key that is down in a game. Returns whether it is to leave it.
fn press(
    (held, look): (&mut HeldWalkKeys, &mut Look),
    play: &mut Play,
    sound: &mut Sound,
    pressed: Pressed,
) -> bool {
    // Whoever wants their seat back from a bot asks for nothing else with that key.
    if play.come_back() {
        return false;
    }
    walk(held, look, play, pressed);
    if pressed.0.repeat {
        return false;
    }
    phrases::on(&pressed.0.logical_key).inspect(|phrase| play.speak(*phrase));
    act((held, look), play, sound, pressed)
}

/// Does what a key other than a walking key is for in a game. Returns whether that is to
/// leave it.
fn act(
    (held, look): (&mut HeldWalkKeys, &mut Look),
    play: &mut Play,
    sound: &mut Sound,
    (key, _, has_releases): Pressed,
) -> bool {
    match key.key_code {
        KeyCode::Space if play.view().humans.is_some() && play.humans().is_none() => {
            play.reveal();
        }
        KeyCode::Space | KeyCode::Escape if play.is_finished() => return true,
        KeyCode::Space if look.plot().is_some() => look.stop(),
        KeyCode::KeyF if play.can_hurry() => play.change_speed(),
        KeyCode::KeyM => sound.turn(1),
        key => held.ask(key, has_releases),
    }
    false
}

/// Does what a pressed walking key does now: looks round if it is free for that, and
/// otherwise walks, from plot to plot in a land rush without key releases, as a
/// tap there counts as held long enough to pass several.
fn walk(held: &mut HeldWalkKeys, look: &mut Look, play: &Play, pressed: Pressed) {
    let (key, _, has_releases) = pressed;
    if look::is_free(play) {
        // A key still held from before does not bring up the map.
        if !key.repeat || look.plot().is_some() {
            let way = held.hop(pressed);
            way.inspect(|way| look.go(*way, play));
        }
    } else if !has_releases && matches!(play.view().phase, Phase::LandRush(_)) {
        let way = held.hop(pressed);
        held.hops.extend(way);
    } else {
        held.press(key.key_code);
    }
}

/// Leaves the game for the title, where it waits unless it is over. If they are
/// `is_staying` it is for the room where others wait for another, or after a game with
/// strangers for the box that leads to more of them. The next one is on a new map, and
/// hears no key of this one.
pub(in crate::game) fn leave(
    (play, desk, menu, open): (&mut Play, &mut Desk, &mut Menu, &mut Open),
    held: &mut HeldWalkKeys,
    look: &mut Look,
    is_staying: bool,
) {
    let finds_more = is_staying && play.is_open() && play.view().phase == Phase::Over;
    *menu = desk.put_away(play, is_staying && !finds_more);
    if finds_more {
        *menu = Menu::Title(Entry::Online);
        *open = Open::Online(Field::Strangers);
    }
    *look = Look::default();
    (held.keys, held.sent) = (Vec::new(), None);
}

/// Tells the rules when the held keys add up to a new direction, and what else
/// was asked for.
pub(in crate::game) fn send(mut held: ResMut<HeldWalkKeys>, mut play: ResMut<Play>) {
    for way in std::mem::take(&mut held.hops) {
        play.say(Input::Walk(Some(way)));
        play.say(Input::Walk(None));
        held.sent = None;
    }
    let direction = held.direction();
    if direction != held.sent {
        held.sent = direction;
        play.say(Input::Walk(direction));
    }
    for input in std::mem::take(&mut held.asks) {
        play.say(input);
    }
}

/// Stands still while something keeps the keys from a game that goes on all the same.
/// Whoever still holds one then walks on.
pub(in crate::game) fn stand(mut held: ResMut<HeldWalkKeys>, mut play: ResMut<Play>) {
    if held.sent.take().is_some() {
        play.say(Input::Walk(None));
    }
}

pub(in crate::game) fn install(app: &mut App) {
    app.init_resource::<HeldWalkKeys>();
}
