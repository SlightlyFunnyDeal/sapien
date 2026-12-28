//! Which games there are, and who may still come in.

use std::collections::HashMap;
use std::io;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::SyncSender;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use sapien::host::{Code, Denial, Hello, Kept, Room, ServerMsg, Who};
use sapien::sim::Rules;
use tokio::sync::{mpsc, watch};
use tokio::task::spawn_blocking;
use tokio::time::Instant;

use super::bans::Bans;
use super::keeper::{Keeper, now};
use super::network::Network;
use super::say;
use super::table::{self, Asks, Comer, Knock};
use super::tally::{Place, Tally, locked};
use super::visits::Visit;

/// How many games there can be at once.
pub(super) const GAMES: usize = 100;
/// How many of them people from one network can have made.
pub(super) const MADE: usize = 8;
/// How many lines one key can have at once: one to play, and others that were cut when
/// that is not known here yet.
pub(super) const LINES: usize = 3;
/// How many wrong codes may come from one network in this time.
pub(super) const GUESSES: usize = 10;
const GUESSING: Duration = Duration::from_mins(10);
/// How much of what people say to a game can wait.
const INBOX: usize = 64;
/// How much of what a game says can wait for a slow line. Views beyond that are left out.
pub(super) const OUTBOX: usize = 20;

/// Everything that goes on in the server.
#[derive(Debug)]
pub(super) struct Lobby {
    /// The way to each game, and where it was made from. A way that is closed leads
    /// nowhere: the game is over.
    games: Mutex<HashMap<Code, (mpsc::Sender<Knock>, Network)>>,
    /// The ways to the games with strangers, the newest last.
    pub(super) queue: tokio::sync::Mutex<Vec<mpsc::Sender<Knock>>>,
    lines: Tally<Who>,
    /// When the wrong codes of late came, by the network they came from.
    guesses: Mutex<HashMap<Network, Vec<Instant>>>,
    bans: watch::Sender<Bans>,
    is_closing: AtomicBool,
    next_line: AtomicU64,
    keeper: Keeper,
    /// To whoever writes down who comes.
    notes: SyncSender<(u64, Visit)>,
}

/// What joins somebody's line to a game.
#[derive(Debug)]
pub(super) struct Way {
    /// The line's own number.
    pub line: u64,
    pub to: mpsc::Sender<Knock>,
    pub from: mpsc::Receiver<ServerMsg>,
}

/// Whether a wrong code that came then still counts.
fn is_recent(then: &Instant) -> bool {
    then.elapsed() < GUESSING
}

impl Lobby {
    pub fn new(keeper: Keeper) -> Self {
        Self {
            games: Mutex::default(),
            queue: tokio::sync::Mutex::default(),
            lines: Tally::new(LINES),
            guesses: Mutex::default(),
            bans: watch::Sender::default(),
            is_closing: AtomicBool::new(false),
            next_line: AtomicU64::new(0),
            notes: keeper.clone().listen(),
            keeper,
        }
    }

    /// Gives the line of somebody a number.
    pub fn comer(&self, who: Who, from: Network) -> Comer {
        let line = self.next_line.fetch_add(1, Ordering::Relaxed);
        Comer { who, from, line }
    }

    /// Lets their key have one more line, unless it has too many or they are kept out.
    pub fn admit(&self, comer: Comer) -> Result<Place, Denial> {
        if self.bans.borrow().has(comer.who, comer.from) {
            return Err(Denial::Banned);
        }
        self.lines.take(comer.who).ok_or(Denial::Busy)
    }

    /// Waits until they are kept out.
    pub async fn banned(&self, comer: Comer) {
        let mut bans = self.bans.subscribe();
        // It only fails once there is no lobby any more.
        let _ = bans.wait_for(|bans| bans.has(comer.who, comer.from)).await;
    }

    /// Reads the list of who is kept out, and heeds it if it says something else than
    /// `last`. While it can't be read there is no `last`, and what it said before holds.
    pub async fn heed(&self, last: &mut Option<String>) {
        let text = match self.ask(Keeper::bans).await {
            Ok(text) => text,
            Err(error) => {
                if last.take().is_some() {
                    say(format_args!("the bans stay, but can't be read: {error}"));
                }
                return;
            }
        };
        if last.as_ref() == Some(&text) {
            return;
        }
        let (bans, wrong) = Bans::read(&text);
        for line in wrong {
            say(format_args!("bans, line {line}: no key and no network"));
        }
        say(format_args!("bans: {}", bans.len()));
        self.bans.send_replace(bans);
        *last = Some(text);
    }

    /// Brings somebody to the game they ask for, or to a new one. It may still turn them
    /// away.
    pub async fn enter(self: &Arc<Self>, hello: Hello, comer: Comer) -> Result<Way, Denial> {
        if hello.is_open {
            return self.meet(hello, comer).await;
        }
        let (to, is_shut) = self.find(&hello, comer.from)?;
        let way = knock(to, hello, comer, Asks::Code { is_shut }).await;
        // It may have ended just now.
        way.ok_or(Denial::NoSuchGame)
    }

    /// The way to the game somebody asks for, or to a new one, and whether it is only for
    /// those who have a place there, as too many wrong codes came from their network.
    pub fn find(
        self: &Arc<Self>,
        hello: &Hello,
        from: Network,
    ) -> Result<(mpsc::Sender<Knock>, bool), Denial> {
        let Some(code) = hello.code else {
            return Ok((self.open(hello, from)?, false));
        };
        let mut guesses = locked(&self.guesses);
        let is_shut = guesses.get_mut(&from).is_some_and(|times| {
            times.retain(is_recent);
            times.len() >= GUESSES
        });
        if let Some(game) = self.game(code) {
            return Ok((game, is_shut));
        }
        if is_shut {
            return Err(Denial::Busy);
        }
        guesses.entry(from).or_default().push(Instant::now());
        Err(Denial::NoSuchGame)
    }

    /// The way to the game with this code, if there is one.
    pub(super) fn game(&self, code: Code) -> Option<mpsc::Sender<Knock>> {
        let game = locked(&self.games).get(&code).cloned();
        let (game, _) = game.filter(|(game, _)| !game.is_closed())?;
        Some(game)
    }

    /// Forgets the networks from which no wrong code came of late. There can be many, so
    /// that is not for whoever comes next to wait for.
    pub fn forget(&self) {
        locked(&self.guesses).retain(|_, times| times.last().is_some_and(is_recent));
    }

    /// Opens a new game, for strangers if that is what they want.
    pub(super) fn open(
        self: &Arc<Self>,
        hello: &Hello,
        from: Network,
    ) -> Result<mpsc::Sender<Knock>, Denial> {
        // Neither a code nor a seed may be one that can be guessed.
        let seed = getrandom::u64().map_err(|_| Denial::Busy)?;
        let random = || getrandom::u32().map_err(|_| Denial::Busy);
        let mut games = locked(&self.games);
        if self.is_closing() {
            return Err(Denial::Closing);
        }
        games.retain(|_, (game, _)| !game.is_closed());
        let made = games.values().filter(|(_, by)| *by == from).count();
        if games.len() >= GAMES || made >= MADE {
            return Err(Denial::Busy);
        }
        let mut code = Code::nth(random()?);
        while games.contains_key(&code) {
            code = Code::nth(random()?);
        }
        let (game, knocks) = mpsc::channel(INBOX);
        games.insert(code, (game.clone(), from));
        drop(games);
        let room = Room::new(code, hello.opening, Rules::standard(), seed);
        let mut room = room.hurried(hello.is_quick);
        if hello.is_open {
            room = room.among_strangers();
        }
        tokio::spawn(table::run(code, room, knocks, Arc::clone(self)));
        Ok(game)
    }

    /// Writes down a game that was finished.
    pub async fn keep(&self, code: Code, game: Kept) {
        if let Err(error) = self.ask(move |keeper| keeper.keep(code, &game)).await {
            say(format_args!("{code} could not be kept: {error}"));
        }
    }

    /// Writes down that somebody came, unless the disk is far behind.
    pub fn note(&self, visit: Visit) {
        let _ = self.notes.try_send((now(), visit));
    }

    /// Deletes what was kept for long enough, and what is too much.
    pub async fn tidy(&self) {
        if let Err(error) = self.ask(|keeper| keeper.tidy(now())).await {
            say(format_args!("something old could not be deleted: {error}"));
        }
    }

    /// Has the keeper do something, for which the disk may take its time.
    async fn ask<T: Send + 'static>(
        &self,
        what: impl FnOnce(&Keeper) -> io::Result<T> + Send + 'static,
    ) -> io::Result<T> {
        let keeper = self.keeper.clone();
        let done = spawn_blocking(move || what(&keeper)).await;
        done.unwrap_or_else(|error| Err(io::Error::other(error)))
    }

    /// Takes no new games from now on, and returns how many there are.
    pub fn close(&self) -> usize {
        let mut games = locked(&self.games);
        self.is_closing.store(true, Ordering::Relaxed);
        games.retain(|_, (game, _)| !game.is_closed());
        games.len()
    }

    pub fn is_closing(&self) -> bool {
        self.is_closing.load(Ordering::Relaxed)
    }

    /// Whether there is no game.
    pub fn is_empty(&self) -> bool {
        let games = locked(&self.games);
        games.values().all(|(game, _)| game.is_closed())
    }
}

/// Knocks at a game for somebody. There is no way to it if it is over.
pub(super) async fn knock(
    to: mpsc::Sender<Knock>,
    hello: Hello,
    comer: Comer,
    asks: Asks,
) -> Option<Way> {
    let (tells, from) = mpsc::channel(OUTBOX);
    let enter = Knock::Enter {
        comer,
        hello,
        asks,
        to: tells,
    };
    to.send(enter).await.ok()?;
    let line = comer.line;
    Some(Way { line, to, from })
}
