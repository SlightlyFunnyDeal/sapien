//! Games with strangers: whoever wants one is brought to a game that has a place for them,
//! or waits in a new one for others. A campaign is a game of its own kind.

use std::sync::Arc;
use std::time::Duration;

use sapien::host::{Denial, Hello};
use tokio::sync::mpsc::Sender;
use tokio::sync::oneshot;
use tokio::time::timeout;

use super::lobby::{Lobby, Way, knock};
use super::table::{Asks, Comer, Knock};

/// How long a game may take to say whether it has a place. That is quick, unless its disk
/// hangs while it writes down how it ended.
const ANSWER: Duration = Duration::from_secs(1);

/// What a game says to a stranger.
enum Answer {
    /// They are in, and this is the way.
    In(Way),
    No,
    /// Nothing: it is over, or something is wrong with it.
    Silence,
}

impl Lobby {
    /// Brings somebody to a game with strangers: to the one they have a place in, if
    /// their line was cut while they waited, and otherwise to the newest that has a place
    /// for them. If one waits to begin it is that. When there is none they wait in a new
    /// one.
    pub(super) async fn meet(self: &Arc<Self>, hello: Hello, comer: Comer) -> Result<Way, Denial> {
        let own = hello.code.and_then(|code| self.game(code));
        if let Some(game) = own
            && let Answer::In(way) = ask(&game, hello, comer, true).await
        {
            return Ok(way);
        }
        // Whoever comes next waits until this one has found a place, so that the two meet.
        let mut games = self.queue.lock().await;
        for at in (0..games.len()).rev() {
            match ask(&games[at], hello, comer, false).await {
                Answer::In(way) => return Ok(way),
                Answer::No => {}
                Answer::Silence => _ = games.remove(at),
            }
        }
        let game = self.open(&hello, comer.from)?;
        games.push(game.clone());
        match ask(&game, hello, comer, false).await {
            Answer::In(way) => Ok(way),
            _ => Err(Denial::Busy),
        }
    }
}

/// Asks a game whether it has a place for a stranger. If it `is_back` that is the one they
/// have there.
async fn ask(game: &Sender<Knock>, hello: Hello, comer: Comer, is_back: bool) -> Answer {
    let (is_in, answer) = oneshot::channel();
    let asks = Asks::Strangers { is_back, is_in };
    let answered = timeout(ANSWER, async {
        let way = knock(game.clone(), hello, comer, asks).await?;
        Some((way, answer.await.ok()?))
    });
    match answered.await {
        Ok(Some((way, true))) => Answer::In(way),
        Ok(Some((_, false))) => Answer::No,
        _ => Answer::Silence,
    }
}
