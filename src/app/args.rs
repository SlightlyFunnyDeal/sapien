//! What the command line asks for, and what a page's address does.

#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;
use std::time::Duration;

#[cfg(not(target_arch = "wasm32"))]
use super::ssh::Place;
#[cfg(not(target_arch = "wasm32"))]
use crate::host::Code;

/// The longest round trip worth trying, in milliseconds.
const MAX_LAG_MS: u64 = 2000;

#[cfg(not(target_arch = "wasm32"))]
pub(in crate::app) const USAGE: &str = "S.A.P.I.E.N.: a trading game with cats.

Usage: sapien [--on <host[:port]> [--join <code>]] [--data <folder>] [--lag <ms>]

Options:
  --on <host>    Play with others on this server, in a new game. Its port is 2222
                 unless named, as in host:port or [2001:db8::7]:22. It notes your key
                 and address for two weeks
  --join <code>  Join the game there that has this code, or go back to it
  --data <folder>
                 Keep everything here: the game that waits, the settings and the key
                 a server knows you by. With a folder each, two windows on one machine
                 are two players
  --lag <ms>     Play as if on a server this far away, from 0 to 2000 milliseconds
                 there and back. Such a game is not kept
  -h, --help     Print this help
  -V, --version  Print the version";

/// What a command line asks the program to do.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::app) enum Launch {
    /// Play, as if on a server `lag` away, or here if that is nothing. With a server it
    /// is there, and in the game with the code if there is one. What is kept goes into the
    /// folder, or where the platform has it.
    Play {
        lag: Duration,
        server: Option<(String, Option<Code>)>,
        folder: Option<PathBuf>,
    },
    Help,
    Version,
}

/// Reads a round trip in whole milliseconds, or `None` when the text is not a
/// number from 0 to 2000.
pub(in crate::app) fn parse_lag(text: &str) -> Option<Duration> {
    let millis: u64 = text.parse().ok()?;
    (millis <= MAX_LAG_MS).then(|| Duration::from_millis(millis))
}

/// The round trip a page's query string asks for, as in `?lag=150`. Anything
/// else, one that makes no sense included, is none: a page has nowhere to refuse.
#[cfg(any(target_arch = "wasm32", test))]
pub(in crate::app) fn lag_in_query(query: &str) -> Duration {
    query
        .trim_start_matches('?')
        .split('&')
        .find_map(|pair| pair.strip_prefix("lag="))
        .and_then(parse_lag)
        .unwrap_or_default()
}

/// Decides what the arguments after the program's name ask for. The error says why they
/// make no sense.
#[cfg(not(target_arch = "wasm32"))]
pub(in crate::app) fn launch(args: &[String]) -> Result<Launch, String> {
    let (mut lag, mut on, mut join, mut folder) = (None, None, None, None);
    let mut args = args.iter().map(String::as_str);
    while let Some(arg) = args.next() {
        let (name, value) = match arg {
            "-h" | "--help" => return Ok(Launch::Help),
            "-V" | "--version" => return Ok(Launch::Version),
            "--lag" | "--on" | "--join" | "--data" => (arg, args.next()),
            _ => match arg.split_once('=') {
                Some((name, value)) => (name, Some(value)),
                None => (arg, None),
            },
        };
        let value = value.unwrap_or_default();
        match name {
            "--lag" => {
                let parsed = parse_lag(value).ok_or_else(|| {
                    format!("--lag takes a whole number of milliseconds from 0 to {MAX_LAG_MS}")
                });
                lag = Some(parsed?);
            }
            "--on" => {
                let place = value.parse::<Place>();
                place.map_err(|why| format!("--on takes a server. {why}"))?;
                on = Some(value.to_owned());
            }
            "--data" if value.is_empty() => return Err("--data takes a folder".into()),
            "--data" => folder = Some(PathBuf::from(value)),
            "--join" => {
                let parsed = value.parse::<Code>();
                join = Some(parsed.map_err(|why| format!("--join takes a code: {why}"))?);
            }
            _ => return Err(format!("unexpected argument: {arg}")),
        }
    }
    match (on, join, lag) {
        (Some(_), _, Some(_)) => Err("a server is as far away as it is, so no --lag".into()),
        (None, Some(_), _) => Err("--join needs --on, to know which server has the game".into()),
        (on, code, lag) => Ok(Launch::Play {
            lag: lag.unwrap_or_default(),
            server: on.map(|server| (server, code)),
            folder,
        }),
    }
}
