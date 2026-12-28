//! What the command line asks for.

use std::net::{Ipv6Addr, SocketAddr};
use std::path::PathBuf;

use sapien::host::PORT;

pub(super) const USAGE: &str =
    "The server of S.A.P.I.E.N.: games by code or with strangers, over SSH.

Usage: sapiend --data <folder> [--listen <address:port>]
       sapiend replay <file>

Options:
  --data <folder>          Where its key and the finished games are kept
  --listen <address:port>  Where it answers ([::]:2222)
  -h, --help               Print this help
  -V, --version            Print the version

replay plays a finished game again, and says how it ended.

SIGTERM has it take no new games and end once those that are on are over. A
second one, or SIGINT, ends it at once.";

/// What to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Order {
    Serve { folder: PathBuf, listen: SocketAddr },
    Replay(PathBuf),
    Help,
    Version,
}

/// Reads the arguments after the program's name. The error says what is wrong with them.
pub(super) fn order(args: &[String]) -> Result<Order, String> {
    let mut args = args.iter().map(String::as_str);
    let (mut folder, mut listen) = (None, SocketAddr::from((Ipv6Addr::UNSPECIFIED, PORT)));
    while let Some(arg) = args.next() {
        let value = args.next();
        match (arg, value) {
            ("-h" | "--help", _) => return Ok(Order::Help),
            ("-V" | "--version", _) => return Ok(Order::Version),
            ("replay", Some(file)) if folder.is_none() => {
                return match args.next() {
                    None => Ok(Order::Replay(file.into())),
                    Some(more) => Err(format!("unexpected argument: {more}")),
                };
            }
            ("--data", Some(path)) => folder = Some(PathBuf::from(path)),
            ("--listen", Some(address)) => {
                let refused = |_| format!("{address} is not an address and a port");
                listen = address.parse().map_err(refused)?;
            }
            ("--data" | "--listen" | "replay", None) => return Err(format!("{arg} of what?")),
            _ => return Err(format!("unexpected argument: {arg}")),
        }
    }
    let folder = folder.ok_or("--data has to say where to keep things")?;
    Ok(Order::Serve { folder, listen })
}
