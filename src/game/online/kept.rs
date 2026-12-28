//! What the box for games on servers has from one run of the program to the next, and
//! the way back into a game that goes on without its player.

use bevy_app::AppExit;
use bevy_ecs::prelude::{Local, MessageReader, Res, ResMut};
use serde::{Deserialize, Serialize};

use super::Online;
use super::form::is_in_address;
use super::words::plain;
use crate::game::menu::Menu;
use crate::game::pause::Open;
use crate::game::play::Play;
use crate::game::shelf::{Item, Storage};
use crate::host::{Code, Name};
use crate::sim::Cat;

/// What was typed last, the cat of last time, the game that was left, and whether others
/// may speak.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(in crate::game) struct Kept {
    pub name: Name,
    pub server: String,
    pub code: String,
    pub cat: Cat,
    pub left: Option<Left>,
    /// Whether nothing is heard of what others say.
    pub is_muted: bool,
}

/// A game that has begun and is not over, as far as this player knows. While they are
/// gone a bot has their seat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(in crate::game) struct Left {
    pub server: String,
    pub code: Code,
}

impl Kept {
    /// The same with nothing in it that can't be typed.
    fn cleaned(mut self) -> Self {
        self.server.retain(is_in_address);
        self.code.retain(|letter| letter.is_ascii_uppercase());
        if let Some(left) = &mut self.left {
            left.server.retain(is_in_address);
        }
        self
    }
}

impl Online {
    /// The server on which a game waits for this player, if one does.
    pub(in crate::game) fn left(&self) -> Option<String> {
        let left = self.kept.left.as_ref().filter(|_| self.is_there());
        // As long as an IPv6 address with a port can be.
        // shortcut: a large window has room for four digits of the port and cuts a fifth.
        // Once somebody runs a server there, the thin letters would fit.
        left.map(|left| plain(&left.server, 47))
    }
}

/// Brings back what was kept, before anything is drawn.
pub(super) fn recall(mut online: ResMut<Online>, storage: Res<Storage>) {
    let bytes = storage.read(Item::Online);
    let kept = bytes.and_then(|bytes| ron::de::from_bytes::<Kept>(&bytes).ok());
    if let Some(kept) = kept {
        online.kept = kept.cleaned();
    }
}

/// Notes the game that is played as one to come back to, until it is over, and keeps
/// all of it whenever something changes, or once the box in which it does is closed.
pub(in crate::game) fn keep(
    (menu, play, open): (Res<Menu>, Res<Play>, Res<Open>),
    mut exits: MessageReader<AppExit>,
    mut online: ResMut<Online>,
    mut storage: ResMut<Storage>,
    mut last: Local<Option<Kept>>,
) {
    let kept = &mut online.kept;
    if *menu == Menu::Playing
        && let Some(code) = play.code()
    {
        let server = kept.server.clone();
        kept.left = play.goes_on().then_some(Left { server, code });
    }
    let is_typing = matches!(*open, Open::Online(_)) && exits.read().count() == 0;
    if last.as_ref() == Some(kept) || is_typing && last.is_some() {
        return;
    }
    let is_first = last.replace(kept.clone()).is_none();
    if !is_first && let Ok(text) = ron::to_string(kept) {
        storage.write(Item::Online, text.as_bytes());
    }
}
