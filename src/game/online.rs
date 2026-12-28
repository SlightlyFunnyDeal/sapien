//! Games on servers: the way there, waiting for one to begin, and what the box on the
//! title that leads to them does.

pub(in crate::game) mod form;
pub(in crate::game) mod kept;
mod words;

pub(in crate::game) use words::{awaited, moved, trouble, wait_for};

use std::fmt::Debug;

use bevy_app::{App, PostStartup, Startup};
use bevy_ecs::prelude::{DetectChangesMut, Res, ResMut, Resource};
use bevy_time::Time;

use super::input::{self, HeldWalkKeys};
use super::look::Look;
use super::lounge;
use super::menu::{Entry, Menu};
use super::pause::Open;
use super::play::{Play, SEAT};
use super::save::Desk;
use super::settings::Settings;
use crate::host::{Choice, Code, Contact, Denial, Far, Hello, Line, Phrase, Waiting};
use crate::sim::{Opening, Phase, View};
use form::Field;
use kept::{Kept, Left};
use words::{denied, plain};

/// Opens lines to servers. Whoever launches the game has one, where there is a way there.
pub trait Opener: Debug + Send + Sync + 'static {
    /// A line to the server with this address.
    ///
    /// # Errors
    ///
    /// Returns what is wrong with the address, if something is.
    fn open(&self, server: &str) -> Result<Box<dyn Line>, String>;
}

/// The way to games on servers. Insert it before the first frame. Without it all games
/// are here, and the title has no row for others.
#[derive(Resource, Debug, Default)]
pub struct Online {
    opener: Option<Box<dyn Opener>>,
    /// Where the first game is, if it is on a server: the one there with the code, or a
    /// new one.
    ahead: Option<(String, Option<Code>)>,
    /// The game that was asked for and has not begun.
    asked: Option<Far>,
    /// What stands in the box.
    kept: Kept,
    /// Why what was last asked for in the box can't be had.
    wrong: String,
}

/// What a new game is made with, and whether bots' turns go by at twice the speed there.
pub(in crate::game) type Made = (Opening, bool);

impl Online {
    /// Lines come from `opener`.
    #[must_use]
    pub fn through(opener: impl Opener) -> Self {
        Self {
            opener: Some(Box::new(opener)),
            ..Self::default()
        }
    }

    /// The same, and the first game is on this server: the one with this code, or a new
    /// one.
    #[must_use]
    pub fn to(self, server: &str, code: Option<Code>) -> Self {
        Self {
            ahead: Some((server.into(), code)),
            ..self
        }
    }

    /// Whether there is a way to a server.
    pub(in crate::game) const fn is_there(&self) -> bool {
        self.opener.is_some()
    }

    /// Asks the server in the box for the game with this code, for one with strangers if it
    /// `is_open`, or for a new one, with what that is `made` with. Returns whether there is
    /// one to wait for now, and otherwise says why not.
    fn ask(&mut self, code: Option<Code>, is_open: bool, (opening, is_quick): Made) -> bool {
        let Some(opener) = &self.opener else {
            return false;
        };
        let hello = Hello {
            code,
            is_open,
            name: self.kept.name,
            cat: self.kept.cat,
            opening,
            is_quick,
        };
        match opener.open(&self.kept.server) {
            Ok(line) => self.asked = Some(Far::join(line, hello)),
            Err(why) => self.wrong = why,
        }
        self.asked.is_some()
    }

    /// The room of the game that is waited for, as last heard, once the server has told of
    /// it.
    pub(in crate::game) fn room(&self) -> Option<&Waiting> {
        self.asked.as_ref()?.room()
    }

    /// The same while the line is on.
    ///
    /// # Errors
    ///
    /// Returns what the bottom line says while there is none.
    pub(in crate::game) fn room_now(&self) -> Result<&Waiting, String> {
        let contact = self.asked.as_ref().map(Far::contact);
        match (contact, self.room()) {
            (Some(Contact::On), Some(room)) => Ok(room),
            (Some(Contact::Lost(why)), _) => {
                let why = plain(why, 50);
                Err(format!("No line yet: {why}. Trying again."))
            }
            (Some(Contact::Denied(denial)), _) => Err(denied(denial)),
            _ => Err("Someone is scratching at the server's door.".into()),
        }
    }

    /// Whether the game that is waited for is one with strangers.
    pub(in crate::game) fn is_open(&self) -> bool {
        self.asked.as_ref().is_some_and(Far::is_open)
    }

    /// Whether the server won't have this player.
    pub(in crate::game) fn is_denied(&self) -> bool {
        self.asked.as_ref().is_some_and(Far::is_denied)
    }

    /// Goes on to the next of what there is to choose, or back to the one before.
    pub(in crate::game) fn choose(&mut self, what: Choice, is_back: bool) {
        if let Some(far) = &mut self.asked {
            far.choose(what, is_back);
        }
    }

    /// Says something to everybody in the room.
    pub(in crate::game) fn speak(&mut self, phrase: Phrase) {
        if let Some(far) = &mut self.asked {
            far.speak(phrase);
        }
    }

    /// What was said in the room since this was last asked, and by which of those there.
    pub(in crate::game) fn take_heard(&mut self) -> Vec<(u8, Phrase)> {
        let heard = self.asked.as_mut().map(Far::take_heard);
        let heard = heard.into_iter().flatten();
        heard.map(|(who, _, phrase)| (who, phrase)).collect()
    }

    /// Whether this player wants to hear nothing of what others say.
    pub(in crate::game) const fn is_muted(&self) -> bool {
        self.kept.is_muted
    }

    /// Has them hear it again, or no more.
    pub(in crate::game) const fn mute(&mut self) {
        self.kept.is_muted = !self.kept.is_muted;
    }

    /// Has the game begin, if that is for this player to say.
    pub(in crate::game) fn begin(&mut self) {
        if let Some(far) = &mut self.asked {
            far.start();
        }
    }

    /// Stays on the line of a game that is over, for the next one there, and returns the
    /// room where people wait for it. There is none if the server has closed that.
    pub(in crate::game) fn stay(&mut self, far: Option<Far>) -> Option<Menu> {
        self.asked = far.filter(|far| far.is_done() && !far.is_denied());
        let room = Menu::Lounge(lounge::Line::Ready, self.kept.cat);
        self.asked.is_some().then_some(room)
    }

    /// Waits no longer.
    pub(in crate::game) fn leave(&mut self) {
        self.asked = None;
    }
}

/// Whether there is no game to come back to there, as far as this client was told.
pub(in crate::game) const fn is_gone(far: &Far) -> bool {
    matches!(
        far.contact(),
        Contact::Denied(Denial::NoSuchGame | Denial::Banned)
    )
}

/// Whether a bot plays for this player.
pub(in crate::game) fn is_replaced(view: &View) -> bool {
    !view.people[usize::from(SEAT.0)] && view.phase != Phase::Over
}

/// Waits for a game that was asked for, and plays it once it begins. What the server
/// says of it is what the box has from then on. After a game on a server that is where
/// this leads too, once there is nothing to read any more.
pub(in crate::game) fn wait(
    (time, mut desk): (Res<Time>, Desk),
    (mut menu, mut open, mut play): (ResMut<Menu>, ResMut<Open>, ResMut<Play>),
    (mut held, mut look): (ResMut<HeldWalkKeys>, ResMut<Look>),
) {
    if *menu == Menu::Playing && play.is_taken_along() {
        if !play.has_next_begun() {
            *open = Open::Nothing;
        }
        let screens = (&mut *play, &mut desk, &mut *menu, &mut *open);
        input::leave(screens, &mut held, &mut look, true);
    }
    let Online { asked, kept, .. } = &mut *desk.online;
    let Some(far) = asked else {
        return;
    };
    far.pass(time.delta());
    if let Some(code) = far.code() {
        // That of a game with strangers is of no use to anybody who has no chair there.
        if !far.is_open() {
            kept.code = code.to_string();
        }
        if is_gone(far) || far.room().is_some() {
            let is_it = |left: &mut Left| left.server == kept.server && left.code == code;
            kept.left.take_if(is_it);
        }
    }
    if let Some(room) = far.room() {
        kept.cat = room.people[usize::from(room.you)].cat;
        if let Menu::Lounge(line, _) = *menu {
            menu.set_if_neq(Menu::Lounge(line.within(room), kept.cat));
        }
    }
    if let Some(opening) = far.take_opening()
        && let Some(far) = asked.take()
    {
        play.join(far, opening);
        *menu = Menu::Playing;
    }
}

/// Opens in the waiting room when the first game is on a server, and otherwise on the
/// title, or with the intro until it has been seen.
fn open(
    (mut desk, settings, play): (Desk, Res<Settings>, Res<Play>),
    (mut menu, mut open): (ResMut<Menu>, ResMut<Open>),
) {
    let online = &mut *desk.online;
    if let Some((server, code)) = online.ahead.take() {
        online.kept.server = server;
        if online.ask(code, false, play.made(*settings)) {
            *menu = Menu::Lounge(lounge::Line::default(), online.kept.cat);
        } else {
            *menu = Menu::Title(Entry::Online);
            *open = Open::Online(Field::Server);
        }
    } else {
        let title = desk.title();
        *menu = if desk.intro.is_due {
            desk.intro.begin(title)
        } else {
            title
        };
    }
}

pub(in crate::game) fn install(app: &mut App) {
    app.init_resource::<Online>();
    app.add_systems(Startup, kept::recall);
    app.add_systems(PostStartup, open);
}
