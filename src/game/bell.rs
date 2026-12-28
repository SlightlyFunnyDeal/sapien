//! The bell: in a game on a server it calls back whoever looks at another window, as such
//! a game doesn't wait.

use std::mem::{Discriminant, discriminant};

use bevy_app::App;
use bevy_ecs::prelude::{Local, Message, MessageReader, MessageWriter, Res};
use plurimus::bevy_input::ButtonState;
use plurimus::bevy_input::keyboard::{KeyboardFocusLost, KeyboardInput};

use super::cue::Sound;
use super::menu::Menu;
use super::online;
use super::play::{Play, SEAT};
use crate::sim::Phase;

/// The player can do something now, and their window is not in front. Whoever launches the
/// game has the way to call them.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bell;

/// The phase that is on, if this player has something to do in it.
fn own(play: &Play) -> Option<Discriminant<Phase>> {
    let view = play.view();
    let is_own = match &view.phase {
        Phase::LandRush(_) | Phase::Auction(_) => true,
        phase => phase.acting() == Some(SEAT),
    };
    (is_own && !online::is_replaced(view)).then(|| discriminant(&view.phase))
}

/// Rings as a phase begins in which the player has something to do. A window is taken to
/// be in front again with the next key, as nothing else says so.
pub(in crate::game) fn ring(
    (mut lost, mut keys): (
        MessageReader<KeyboardFocusLost>,
        MessageReader<KeyboardInput>,
    ),
    (menu, play, sound): (Res<Menu>, Res<Play>, Res<Sound>),
    (mut is_away, mut before): (Local<bool>, Local<Option<Discriminant<Phase>>>),
    mut bells: MessageWriter<Bell>,
) {
    if keys.read().any(|key| key.state == ButtonState::Pressed) {
        *is_away = false;
    }
    if lost.read().count() > 0 {
        *is_away = true;
    }
    // A game that is here waits for a key, so it never gets here while they are away.
    let now = own(&play).filter(|_| *menu == Menu::Playing);
    let begins = now.is_some() && now != *before;
    *before = now;
    if begins && *is_away && *sound != Sound::Off {
        bells.write(Bell);
    }
}

pub(in crate::game) fn install(app: &mut App) {
    app.add_message::<Bell>();
}
