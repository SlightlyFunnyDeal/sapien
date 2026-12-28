//! The one game that is kept. It is written down as it goes on, waits on the
//! title once it is left, and is opened by playing it again.

use std::mem::{Discriminant, discriminant};

use bevy_app::{App, AppExit, Startup};
use bevy_ecs::prelude::{Local, MessageReader, Res, ResMut, Resource};
use bevy_ecs::system::SystemParam;

use super::intro::Intro;
use super::menu::{Entry, Menu, entries};
use super::news::News;
use super::online::Online;
use super::pause::Open;
use super::play::Play;
use super::shelf::{Item, Storage};
use crate::host::Kept;
use crate::sim::{Lot, Phase, Rules, SeatId};

/// The game that waits on the title, if one does.
#[derive(Resource, Debug, Default)]
pub(in crate::game) enum Waiting {
    #[default]
    Nothing,
    /// One was kept that can't be opened.
    Lost,
    Left(Box<Play>),
}

impl Waiting {
    pub const fn is_there(&self) -> bool {
        matches!(self, Self::Left(_))
    }
}

/// The game those bytes are of, played again. There is none if they are damaged,
/// or if it comes to something else by the rules as they are now.
fn opened(bytes: &[u8], given: &Rules) -> Option<Box<Play>> {
    Play::again(given, &Kept::opened(bytes)?).map(Box::new)
}

/// What leaving a game and going on with it takes, beside the game.
#[derive(SystemParam)]
pub(in crate::game) struct Desk<'w> {
    waiting: ResMut<'w, Waiting>,
    storage: ResMut<'w, Storage>,
    news: ResMut<'w, News>,
    /// The way to a server, if the next game is there.
    pub online: ResMut<'w, Online>,
    pub intro: ResMut<'w, Intro>,
}

impl Desk<'_> {
    /// The rows the title's menu has now.
    pub fn entries(&self) -> Vec<Entry> {
        entries(self.waiting.is_there(), self.online.is_there())
    }

    /// The title, with the row marked that goes on with what was left.
    pub fn title(&self) -> Menu {
        if self.online.left().is_some() {
            return Menu::Title(Entry::Online);
        }
        Menu::title(self.waiting.is_there())
    }

    /// Leaves the game, which waits from now on unless it is over, and has another
    /// ready on a new map. One that is far away goes on without this client, and what
    /// waited before it still does. Whoever `is_staying` on its line waits for another there,
    /// if the server has room for one. Returns where this leads.
    pub fn put_away(&mut self, play: &mut Play, is_staying: bool) -> Menu {
        if !play.is_far() {
            let bytes = keep_on(&mut self.storage, play);
            let left = bytes.and_then(|bytes| opened(&bytes, play.given()));
            *self.waiting = left.map_or(Waiting::Nothing, Waiting::Left);
        }
        *self.news = News::default();
        let far = play.start_over().filter(|_| is_staying);
        self.online.stay(far).unwrap_or_else(|| self.title())
    }

    /// Goes on with the game that waits, if one does.
    pub fn take_up(&mut self, play: &mut Play) {
        if let Waiting::Left(left) = std::mem::take(&mut *self.waiting) {
            play.resume(*left);
        }
    }
}

/// Keeps the game as it stands, or none once it is over, and returns its bytes. One that
/// is far away leaves what was kept alone.
fn keep_on(storage: &mut Storage, play: &Play) -> Option<Vec<u8>> {
    if play.is_far() {
        return None;
    }
    if play.view().phase == Phase::Over {
        storage.clear(Item::Game);
        return None;
    }
    let bytes = play.record()?.packed();
    storage.write(Item::Game, &bytes);
    Some(bytes)
}

/// Where a game stands: its seed, its phase, whose turn it is or what is sold, and
/// whether something holds it.
type Moment = (u64, Discriminant<Phase>, Option<SeatId>, Option<Lot>, bool);

/// Keeps the game that is played whenever a phase or a turn begins, something
/// opens over it, or the program ends.
pub(in crate::game) fn keep(
    (play, open): (Res<Play>, Res<Open>),
    mut exits: MessageReader<AppExit>,
    mut storage: ResMut<Storage>,
    mut last: Local<Option<Moment>>,
) {
    let now = (
        play.seed(),
        discriminant(&play.view().phase),
        play.acting(),
        play.market().map(|market| market.lot),
        open.is_open(),
    );
    let is_ending = exits.read().count() > 0;
    if last.replace(now) != Some(now) || is_ending {
        keep_on(&mut storage, &play);
    }
}

/// Opens the game that was kept, before the first frame.
fn load((play, storage): (Res<Play>, Res<Storage>), mut waiting: ResMut<Waiting>) {
    if let Some(bytes) = storage.read(Item::Game) {
        *waiting = opened(&bytes, play.given()).map_or(Waiting::Lost, Waiting::Left);
    }
}

pub(in crate::game) fn install(app: &mut App) {
    app.init_resource::<Waiting>();
    app.init_resource::<Storage>();
    app.add_systems(Startup, load);
}
