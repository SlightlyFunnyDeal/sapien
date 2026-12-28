//! The way to a server: the `ssh` this machine has, with a key that is the game's own. It
//! asks for nothing, as the game has the screen, and it goes again when a line was lost.

#[cfg(all(test, unix))]
mod tests;

use std::ffi::OsString;
use std::io::{self, BufRead, BufReader, Read};
use std::net::Ipv6Addr;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::str::FromStr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use crate::game::Opener;
use crate::host::{ClientMsg, Denial, Greeting, Line, News, PORT, SERVICE, ServerMsg, read, write};

/// How long to wait after a line was lost before trying again.
const AGAIN: Duration = Duration::from_secs(1);

/// Where a server is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::app) struct Place {
    host: String,
    port: u16,
}

impl FromStr for Place {
    type Err = &'static str;

    /// Reads `host` or `host:port`. A host is a name or an address, and never something
    /// `ssh` could take for an option. An IPv6 address with a port is in brackets.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        if let Some(host) = ipv6(text) {
            return Ok(Self { host, port: PORT });
        }
        let (host, port) = match text.rsplit_once(':') {
            Some((host, port)) if !text.ends_with(']') => (host, port.parse().ok()),
            _ => (text, Some(PORT)),
        };
        let in_brackets = host.strip_prefix('[').and_then(|it| it.strip_suffix(']'));
        let host = in_brackets.map_or_else(|| is_name(host).then(|| host.into()), ipv6);
        let both = host.zip(port).map(|(host, port)| Self { host, port });
        both.ok_or(
            "A name or an address, and a port after it if it has its own: \
             den.lan:22 or [2001:db8::7]:22.",
        )
    }
}

/// An IPv6 address as it is always written, so that `ssh` knows a server it has met by
/// any spelling.
fn ipv6(text: &str) -> Option<String> {
    let address: Ipv6Addr = text.parse().ok()?;
    Some(address.to_string())
}

/// Whether this can be a name or an IPv4 address.
fn is_name(host: &str) -> bool {
    let is_plain = |it: char| it.is_ascii_alphanumeric() || ".-_".contains(it);
    host.chars().all(is_plain) && !host.is_empty() && !host.starts_with('-')
}

/// Opens lines with the key in this folder.
#[derive(Debug)]
pub(in crate::app) struct Keyed(pub Option<PathBuf>);

impl Opener for Keyed {
    fn open(&self, server: &str) -> Result<Box<dyn Line>, String> {
        let place = server.parse()?;
        Ok(Box::new(Ssh::through("ssh".into(), place, self.0.clone())))
    }
}

/// A line to a server.
#[derive(Debug)]
struct Ssh {
    shared: Arc<Shared>,
    news: Mutex<Receiver<News>>,
}

/// What both ends of the thread that keeps the line open know.
#[derive(Debug, Default)]
struct Shared {
    /// The `ssh` that runs, and where it takes what is said.
    child: Mutex<Option<Child>>,
    to: Mutex<Option<ChildStdin>>,
    is_over: AtomicBool,
}

/// Keeps a line open, on a thread of its own.
#[derive(Debug)]
struct Caller {
    program: OsString,
    place: Place,
    /// Where the key is, and the list of servers it has met.
    folder: Option<PathBuf>,
    shared: Arc<Shared>,
    says: Sender<News>,
}

fn locked<T>(it: &Mutex<T>) -> MutexGuard<'_, T> {
    // Whoever held it can't have left it half done.
    it.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Ssh {
    /// A line to `place` through `program`, with the key in `folder`, which is made the
    /// first time.
    fn through(program: OsString, place: Place, folder: Option<PathBuf>) -> Self {
        let shared = Arc::<Shared>::default();
        let (says, news) = channel();
        let caller = Caller {
            program,
            place,
            folder,
            shared: Arc::clone(&shared),
            says,
        };
        thread::spawn(move || caller.run());
        Self {
            shared,
            news: Mutex::new(news),
        }
    }
}

impl Line for Ssh {
    /// Hands it to `ssh`. That never fills up: a line that takes nothing for a few seconds
    /// is given up, and the pipe holds many minutes of what a person says.
    fn send(&mut self, message: ClientMsg) {
        if let Some(to) = locked(&self.shared.to).as_mut() {
            // If it is cut, the thread that reads finds out.
            let _ = write(to, &message);
        }
    }

    fn poll(&mut self) -> Option<News> {
        let news = self.news.get_mut().unwrap_or_else(PoisonError::into_inner);
        news.try_recv().ok()
    }
}

impl Drop for Ssh {
    fn drop(&mut self) {
        self.shared.is_over.store(true, Ordering::Relaxed);
        if let Some(child) = locked(&self.shared.child).as_mut() {
            // It may have ended by itself.
            let _ = child.kill();
        }
    }
}

impl Caller {
    /// Goes there again and again, until the server says no or nobody wants to any more.
    fn run(self) {
        while !self.shared.is_over.load(Ordering::Relaxed) {
            let ended = self.call();
            *locked(&self.shared.to) = None;
            if let Some(mut child) = locked(&self.shared.child).take() {
                let _ = child.kill();
                let _ = child.wait();
            }
            let why = match ended {
                Ok(()) => return,
                Err(why) => why.to_string(),
            };
            if self.says.send(News::Lost(why)).is_err() {
                return;
            }
            thread::sleep(AGAIN);
        }
    }

    /// Opens a line and passes on what comes over it. Returns once the server has said no,
    /// and otherwise why the line was lost.
    fn call(&self) -> io::Result<()> {
        let folder = self
            .folder
            .as_deref()
            .ok_or_else(|| io::Error::other("there is no place here for the game's key"))?;
        make_key(folder)?;
        let mut child = self.command(folder).spawn().map_err(missing)?;
        let (to, from, errors) = (child.stdin.take(), child.stdout.take(), child.stderr.take());
        {
            let mut place = locked(&self.shared.child);
            *place = Some(child);
            if self.shared.is_over.load(Ordering::Relaxed) {
                return Ok(());
            }
        }
        let (Some(to), Some(from), Some(errors)) = (to, from, errors) else {
            return Err(io::Error::other("ssh has no pipes"));
        };
        let complaint = thread::spawn(move || last_words(errors));
        self.pass_on(to, BufReader::new(from)).map_err(|_| {
            // Whoever ends a line has said why by now, or never will.
            let why = complaint.join().ok().filter(|why| !why.is_empty());
            io::Error::other(why.unwrap_or_else(|| "the server closed it".into()))
        })
    }

    fn pass_on(&self, mut to: ChildStdin, mut from: impl Read) -> io::Result<()> {
        let mine = Greeting::new();
        write(&mut to, &mine)?;
        let theirs: Greeting = read(&mut from)?;
        if !theirs.plays_with(&mine) {
            let denial = Denial::Version(theirs.version);
            self.pass(News::Said(ServerMsg::Denied(denial)))?;
            return Ok(());
        }
        *locked(&self.shared.to) = Some(to);
        self.pass(News::Open)?;
        loop {
            let message = read(&mut from)?;
            let is_last = matches!(message, ServerMsg::Denied(_));
            self.pass(News::Said(message))?;
            if is_last {
                return Ok(());
            }
        }
    }

    fn pass(&self, news: News) -> io::Result<()> {
        self.says.send(news).map_err(io::Error::other)
    }

    /// The command that leads to the server's game and to nothing else, whatever this
    /// machine's own settings for `ssh` are.
    fn command(&self, folder: &Path) -> Command {
        let mut ssh = Command::new(&self.program);
        ssh.args(["-F", "none", "-C", "-l", "sapien", "-p"]);
        ssh.arg(self.place.port.to_string());
        // `ssh` splits a path at its spaces, and gives a percent sign a meaning.
        let file = |name| {
            let path = folder.join(name).display().to_string();
            format!("\"{}\"", path.replace('%', "%%"))
        };
        for option in [
            format!("IdentityFile={}", file(KEY)),
            format!("UserKnownHostsFile={}", file(MET)),
            "IdentitiesOnly=yes".into(),
            "IdentityAgent=none".into(),
            "BatchMode=yes".into(),
            "StrictHostKeyChecking=accept-new".into(),
            "LogLevel=ERROR".into(),
            "ConnectTimeout=5".into(),
            "ServerAliveInterval=2".into(),
            "ServerAliveCountMax=2".into(),
        ] {
            ssh.arg("-o").arg(option);
        }
        ssh.args(["-s", &self.place.host, SERVICE]);
        ssh.stdin(Stdio::piped()).stdout(Stdio::piped());
        ssh.stderr(Stdio::piped());
        ssh
    }
}

/// The game's own key, and the servers it has met, by the names of their files.
const KEY: &str = "key";
const MET: &str = "servers";

/// Makes the game's own key, unless there is one.
fn make_key(folder: &Path) -> io::Result<()> {
    let key = folder.join(KEY);
    if key.exists() {
        return Ok(());
    }
    std::fs::create_dir_all(folder)?;
    let mut keygen = Command::new("ssh-keygen");
    keygen.args(["-q", "-t", "ed25519", "-N", "", "-C", "sapien", "-f"]);
    keygen.arg(key).stdin(Stdio::null());
    // It would write over the game's screen.
    let made = keygen.stdout(Stdio::null()).stderr(Stdio::null()).status();
    if made.map_err(missing)?.success() {
        Ok(())
    } else {
        Err(io::Error::other("ssh-keygen could not make a key"))
    }
}

/// Why a program couldn't be started.
fn missing(error: io::Error) -> io::Error {
    if error.kind() == io::ErrorKind::NotFound {
        return io::Error::other("this machine has no ssh, which online play needs");
    }
    error
}

/// What `ssh` says is wrong: the end of the last thing it says, after what it calls it.
fn last_words(errors: impl Read) -> String {
    let mut last = String::new();
    for line in BufReader::new(errors).lines().map_while(Result::ok) {
        if line.contains("IDENTIFICATION HAS CHANGED") {
            return "it has another key than last time".into();
        }
        if !line.trim().is_empty() {
            last = line.rsplit(": ").next().unwrap_or(&line).trim().into();
        }
    }
    last
}
