//! One person's line, from the greeting to its end: what they may say, and how much of it.

use std::io;
use std::sync::Arc;
use std::time::Duration;

use sapien::host::{ClientMsg, Denial, Greeting, Hello, ServerMsg, pack, unpack};
use serde::Serialize;
use serde::de::DeserializeOwned;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, split};
use tokio::time::{Instant, timeout, timeout_at};

use super::lobby::{Lobby, Way};
use super::table::{Comer, Knock};
use super::visits::{Outcome, Visit};

/// The longest thing anybody can say, in bytes.
const MOST: u32 = 1024;
/// How long a message may take to get out. A line that takes none for as long is given
/// up, though its other end may still answer.
const STUCK: Duration = Duration::from_secs(30);
/// How many things somebody can say in a second, and how many at once when their line
/// had held them up.
const PER_SECOND: f32 = 50.0;
const AT_ONCE: f32 = 200.0;

/// Talks with somebody over `stream` until either end has had enough. They have to have
/// said which game they want before `by`.
pub(super) async fn serve(
    stream: impl AsyncRead + AsyncWrite,
    comer: Comer,
    lobby: &Arc<Lobby>,
    by: Instant,
) {
    let (mut heard, mut said) = split(stream);
    if let Ok(Ok(hello)) = timeout_at(by, greet(&mut heard, &mut said)).await {
        let entered = async {
            let place = lobby.admit(comer)?;
            Ok::<_, Denial>((place, lobby.enter(hello, comer).await?))
        };
        // However it ends, the line is closed, and whoever is at the other end sees that.
        let _ = match entered.await {
            Ok((_place, way)) => tokio::select! {
                done = play(way, &mut heard, &mut said) => done,
                // If half of something else was out they can't read this, but then they
                // come again, and are told.
                () = lobby.banned(comer) => {
                    say(&mut said, &ServerMsg::Denied(Denial::Banned)).await
                }
            },
            Err(denial) => {
                let (code, outcome) = (hello.code, Outcome::Denied(denial.clone()));
                lobby.note(Visit {
                    code,
                    outcome,
                    comer,
                });
                say(&mut said, &ServerMsg::Denied(denial)).await
            }
        };
    }
    let _ = said.shutdown().await;
}

/// Says which version this is, and hears which game they want if theirs plays the same.
async fn greet(
    heard: &mut (impl AsyncRead + Unpin),
    said: &mut (impl AsyncWrite + Unpin),
) -> io::Result<Hello> {
    let mine = Greeting::new();
    say(said, &mine).await?;
    if !hear::<Greeting>(heard).await?.plays_with(&mine) {
        return Err(io::Error::other("their version plays otherwise"));
    }
    match hear(heard).await? {
        ClientMsg::Hello(hello) => Ok(hello),
        _ => Err(io::Error::other("they didn't say which game they want")),
    }
}

/// Carries what is said between somebody and a game.
pub(super) async fn play(
    Way { line, to, mut from }: Way,
    heard: &mut (impl AsyncRead + Unpin),
    said: &mut (impl AsyncWrite + Unpin),
) -> io::Result<()> {
    let listen = async {
        let mut pace = Pace::new(Instant::now());
        loop {
            let message = hear(heard).await?;
            if !pace.allows(Instant::now()) {
                return Err(io::Error::other("they say too much"));
            }
            if to.send(Knock::Said(line, message)).await.is_err() {
                // The game is gone, but maybe not everything it said.
                std::future::pending::<()>().await;
            }
        }
    };
    let tell = async {
        while let Some(message) = from.recv().await {
            say(said, &message).await?;
        }
        Ok(())
    };
    tokio::select! {
        done = listen => done,
        done = tell => done,
    }
}

/// Waits for one message, as `sapien::host::read` does.
async fn hear<M: DeserializeOwned>(from: &mut (impl AsyncRead + Unpin)) -> io::Result<M> {
    let length = from.read_u32_le().await?;
    if length > MOST {
        return Err(io::Error::other("the message is too long"));
    }
    let mut message = vec![0; length as usize];
    from.read_exact(&mut message).await?;
    unpack(&message)
}

async fn say(to: &mut (impl AsyncWrite + Unpin), message: &impl Serialize) -> io::Result<()> {
    timeout(STUCK, to.write_all(&pack(message)?)).await?
}

/// How much more somebody may say just now.
#[derive(Debug)]
pub(super) struct Pace {
    left: f32,
    at: Instant,
}

impl Pace {
    pub const fn new(now: Instant) -> Self {
        Self {
            left: AT_ONCE,
            at: now,
        }
    }

    /// Whether they may say one more thing.
    pub fn allows(&mut self, now: Instant) -> bool {
        let earned = now.duration_since(self.at).as_secs_f32() * PER_SECOND;
        self.left = (self.left + earned).min(AT_ONCE) - 1.0;
        self.at = now;
        self.left >= 0.0
    }
}
