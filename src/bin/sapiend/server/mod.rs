//! What the program is asked for, and how it starts and stops.

mod args;
mod bans;
mod caller;
mod door;
mod keeper;
mod lobby;
mod network;
mod queue;
mod table;
mod tally;
#[cfg(test)]
mod tests;
mod visits;

use std::fmt::Display;
use std::io::{self, Write};
use std::net::SocketAddr;
use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use tokio::net::TcpListener;
use tokio::runtime::Runtime;
use tokio::signal::unix::{Signal, SignalKind, signal};
use tokio::time::interval;

use args::{Order, USAGE, order};
use keeper::Keeper;
use lobby::Lobby;

/// How often the list of who is kept out is looked at, and old wrong codes are forgotten.
const LOOK: Duration = Duration::from_secs(5);
/// How often what is too old or too much is deleted.
const TIDY: Duration = Duration::from_hours(1);
/// How long the last words have to get out before the program ends.
const LAST_WORDS: Duration = Duration::from_secs(1);

/// Does what the arguments ask for. Returns failure when it can't, and 2 when they make
/// no sense.
pub fn run() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let done = match order(&args) {
        Ok(Order::Serve { folder, listen }) => serve(&folder, listen).map(|()| String::new()),
        Ok(Order::Replay(file)) => keeper::replay(&file),
        Ok(Order::Help) => Ok(USAGE.into()),
        Ok(Order::Version) => Ok(concat!("sapiend ", env!("CARGO_PKG_VERSION")).into()),
        Err(why) => {
            say(format_args!("sapiend: {why}\n\n{USAGE}"));
            return ExitCode::from(2);
        }
    };
    match done {
        Ok(text) if text.is_empty() => ExitCode::SUCCESS,
        Ok(text) if writeln!(io::stdout(), "{text}").is_ok() => ExitCode::SUCCESS,
        Ok(_) => ExitCode::FAILURE,
        Err(why) => {
            say(format_args!("sapiend: {why}"));
            ExitCode::FAILURE
        }
    }
}

/// Writes a line to the log, which is standard error. Nobody's address or key belongs
/// there, as nothing here says how long it is kept.
fn say(text: impl Display) {
    // There is nobody left to tell if it is gone.
    let _ = writeln!(io::stderr(), "{text}");
}

/// Serves games until it is told to stop.
fn serve(folder: &Path, listen: SocketAddr) -> io::Result<()> {
    let keeper = Keeper::new(folder)?;
    let key = keeper.key()?;
    let runtime = Runtime::new()?;
    let served = runtime.block_on(async {
        let listener = TcpListener::bind(listen).await?;
        let stops = (
            signal(SignalKind::terminate())?,
            signal(SignalKind::interrupt())?,
        );
        let version = env!("CARGO_PKG_VERSION");
        let address = listener.local_addr()?;
        say(format_args!("sapiend {version} answers on {address}"));
        let lobby = Arc::new(Lobby::new(keeper));
        // Before anybody comes in.
        let mut bans = Some(String::new());
        lobby.heed(&mut bans).await;
        tokio::select! {
            () = door::open(listener, key, Arc::clone(&lobby)) => {}
            () = look_after(&lobby, bans) => {}
            () = finish(stops, &lobby) => {}
        }
        Ok(())
    });
    runtime.shutdown_timeout(LAST_WORDS);
    served
}

/// Does what has to be done again and again, for ever. The list of who is kept out was
/// `bans` when it was last read.
async fn look_after(lobby: &Lobby, mut bans: Option<String>) {
    let (mut looks, mut tidies) = (interval(LOOK), interval(TIDY));
    loop {
        tokio::select! {
            _ = looks.tick() => {
                lobby.forget();
                lobby.heed(&mut bans).await;
            }
            _ = tidies.tick() => lobby.tidy().await,
        }
    }
}

/// Waits until the program is told to stop, and then for the games that are on. Told
/// again, or by an interrupt, it doesn't wait.
async fn finish((mut stop, mut interrupt): (Signal, Signal), lobby: &Lobby) {
    tokio::select! {
        _ = stop.recv() => {}
        _ = interrupt.recv() => return,
    }
    let games = lobby.close();
    say(format_args!("no new games, and {games} to finish"));
    while !lobby.is_empty() {
        tokio::select! {
            () = tokio::time::sleep(Duration::from_millis(200)) => {}
            _ = stop.recv() => return,
            _ = interrupt.recv() => return,
        }
    }
    tokio::time::sleep(LAST_WORDS).await;
}
