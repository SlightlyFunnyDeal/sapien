//! What stays when the program ends: its key, the games that were finished, and for a
//! while who came.

use std::ffi::OsString;
use std::fs::{self, DirEntry};
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{SyncSender, sync_channel};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

use russh::keys::PrivateKey;
use russh::keys::ssh_key::LineEnding;
use russh::keys::ssh_key::private::Ed25519Keypair;
use sapien::host::{Code, Greeting, Kept, Player};
use sapien::sim::{Rules, SeatId};

use super::say;
use super::visits::{DAY, Visit, date, time};

/// After how many days it is forgotten who came. Players are told that it is two weeks.
const REMEMBERED: u64 = 14;
/// How long the list of a day can be, in bytes, so that nobody can fill the disk with it.
/// That is about 100,000 people. Whoever comes later that day is not in it.
const LONGEST: u64 = 10_000_000;
/// How many who came can wait to be written down.
const WAITING: usize = 256;
/// How much the finished games can take up, in bytes: about 40,000 of them.
const GAMES: u64 = 1_000_000_000;

/// The folder it is all in.
#[derive(Debug, Clone)]
pub(super) struct Keeper {
    folder: PathBuf,
}

impl Keeper {
    /// Keeps things in this folder, which is made if it is not there.
    pub fn new(folder: &Path) -> io::Result<Self> {
        fs::create_dir_all(folder.join("games"))?;
        fs::create_dir_all(folder.join("visits"))?;
        Ok(Self {
            folder: folder.into(),
        })
    }

    /// The key people know this server by. It is made the first time.
    pub fn key(&self) -> io::Result<PrivateKey> {
        let path = self.folder.join("key");
        if !path.exists() {
            let mut seed = [0; 32];
            getrandom::fill(&mut seed).map_err(io::Error::other)?;
            let key = PrivateKey::from(Ed25519Keypair::from_seed(&seed));
            // Only its owner may read the file.
            key.write_openssh_file(&path, LineEnding::LF)
                .map_err(io::Error::other)?;
        }
        PrivateKey::read_openssh_file(&path).map_err(io::Error::other)
    }

    /// What the list of who may not play says. Without one that is nothing.
    pub fn bans(&self) -> io::Result<String> {
        match fs::read(self.folder.join("bans")) {
            // A remark in some other encoding is no reason to let everybody in.
            Ok(text) => Ok(String::from_utf8_lossy(&text).into_owned()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(String::new()),
            Err(error) => Err(error),
        }
    }

    /// Writes down a finished game, by when it ended, its code and the version that had it.
    pub fn keep(&self, code: Code, game: &Kept) -> io::Result<()> {
        let name = format!("{}-{code}-{}.game", now(), Greeting::VERSION);
        fs::write(self.folder.join("games").join(name), game.packed())
    }

    /// Writes down who came and when, on a thread of its own, until nobody can tell it any
    /// more. The disk may take its time, and only so many wait for it.
    pub fn listen(self) -> SyncSender<(u64, Visit)> {
        let (tells, told) = sync_channel::<(u64, Visit)>(WAITING);
        thread::spawn(move || {
            let mut is_well = true;
            for (now, visit) in told {
                let noted = self.note(now, &visit);
                if let (true, Err(error)) = (is_well, &noted) {
                    say(format_args!("a visit could not be written down: {error}"));
                }
                is_well = noted.is_ok();
            }
        });
        tells
    }

    /// Writes down that somebody came, so many seconds after 1970 began, unless too many
    /// did that day.
    pub fn note(&self, now: u64, visit: &Visit) -> io::Result<()> {
        let path = self.folder.join("visits").join(date(now / DAY));
        let mut list = fs::OpenOptions::new();
        // It is nobody else's business.
        let mut list = list.append(true).create(true).mode(0o600).open(path)?;
        if list.metadata()?.len() >= LONGEST {
            return Ok(());
        }
        list.write_all(format!("{} {visit}\n", time(now)).as_bytes())
    }

    /// Deletes what was kept for long enough, and the oldest games while they take up too
    /// much.
    pub fn tidy(&self, now: u64) -> io::Result<()> {
        let forgotten = self.forget(now);
        self.make_room().and(forgotten)
    }

    fn forget(&self, now: u64) -> io::Result<()> {
        let last = OsString::from(date((now / DAY).saturating_sub(REMEMBERED)));
        let lists = fs::read_dir(self.folder.join("visits"))?;
        let lists = lists.collect::<io::Result<Vec<_>>>()?;
        let old = lists.iter().filter(|list| list.file_name() <= last);
        delete(old.map(DirEntry::path))
    }

    fn make_room(&self) -> io::Result<()> {
        let mut games = Vec::new();
        for file in fs::read_dir(self.folder.join("games"))? {
            let file = file?;
            let path = file.path();
            // Whatever else somebody put there is theirs.
            if path.extension().is_some_and(|kind| kind == "game") {
                games.push((path, file.metadata()?.len()));
            }
        }
        // Their names begin with when they ended.
        games.sort_unstable();
        let mut room = GAMES;
        let old = games.into_iter().rev().skip_while(|(_, length)| {
            room = room.saturating_sub(*length);
            room > 0
        });
        delete(old.map(|(path, _)| path))
    }
}

/// Deletes all of these files. One that can't be is no reason to keep the others.
fn delete(files: impl Iterator<Item = PathBuf>) -> io::Result<()> {
    let mut done = Ok(());
    for file in files {
        done = fs::remove_file(file).and(done);
    }
    done
}

/// How many seconds have passed since 1970 began.
pub(super) fn now() -> u64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    now.map_or(0, |since| since.as_secs())
}

/// Plays a game that was kept again, and says how it ended and whether that is how it was.
pub(super) fn replay(file: &Path) -> io::Result<String> {
    let game = Kept::opened(&fs::read(file)?)
        .ok_or_else(|| io::Error::other("this version can't read it, or it is damaged"))?;
    let host = game.again(&Rules::standard());
    let view = host.view(SeatId::FIRST);
    let totals = view.journey.totals();
    let crowd = view.humans.unwrap_or_default();
    let lines = view.leaders().map(|seat| {
        let at = usize::from(seat.0);
        let who = match game.players[at] {
            Player::Person(_) => "a person",
            Player::Bot(_) => "a bot",
        };
        let (total, suit) = (totals[at], view.colony.cats[at].suit.name());
        format!("{total:>7}  {suit}, {who}")
    });
    let mut lines = lines.to_vec();
    let total = crowd.worth.total();
    lines.insert(crowd.place(totals), format!("{total:>7}  the humans"));
    let worlds: Vec<_> = view.journey.done.iter().map(|it| it.world.name()).collect();
    let (worlds, round) = (worlds.join(", "), view.colony.round);
    let mut text = format!("{worlds}, {round} rounds\n{}\n", lines.join("\n"));
    text += if host.mark() == game.mark {
        "It came to the same game."
    } else {
        "It came to ANOTHER game than the one that was played. The file's name says which \
         version that was in."
    };
    Ok(text)
}
