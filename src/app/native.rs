//! The launcher for a terminal.

use std::io::{self, IsTerminal, Write};
use std::path::PathBuf;
use std::process::{ExitCode, Termination};
use std::time::{Duration, SystemTime};

use bevy_app::{App, Last, ScheduleRunnerPlugin};
use bevy_ecs::prelude::MessageReader;
use plurimus::TerminalPlugins;
use plurimus::backend::crossterm::CrosstermPlugin;
use plurimus::raster::ColorDepth;

use crate::audio::AudioPlugin;
use crate::game::{Bell, GamePlugin, Online, Storage};
use crate::host::Code;
use crate::sim::Rules;

use super::args::{Launch, USAGE, launch};
use super::files::Files;
use super::ssh::Keyed;

/// How long a frame lasts: 60 a second.
const FRAME: Duration = Duration::from_millis(16);

/// Runs the game in the terminal, here or on a server, or answers `--help` and
/// `--version`.
///
/// Returns failure when stdout is not a terminal, and 2 when the arguments
/// make no sense.
///
/// # Panics
///
/// Panics when the terminal cannot be set up. Plurimus restores the terminal
/// before the message prints.
pub fn run() -> ExitCode {
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    match launch(&args) {
        Ok(Launch::Play {
            lag,
            server,
            folder,
        }) => play(lag, server, folder),
        Ok(Launch::Help) => print(USAGE),
        Ok(Launch::Version) => print(concat!("sapien ", env!("CARGO_PKG_VERSION"))),
        Err(why) => {
            // Nothing useful is left to do if stderr is gone too.
            let _ = writeln!(io::stderr(), "sapien: {why}\n\n{USAGE}");
            ExitCode::from(2)
        }
    }
}

fn play(
    lag: Duration,
    server: Option<(String, Option<Code>)>,
    folder: Option<PathBuf>,
) -> ExitCode {
    if !io::stdout().is_terminal() {
        let _ = writeln!(io::stderr(), "sapien: stdout is not a terminal to draw on");
        return ExitCode::FAILURE;
    }
    let mut app = App::new();
    app.add_plugins((
        // First, while the terminal is still itself.
        AudioPlugin,
        ScheduleRunnerPlugin::run_loop(FRAME),
        TerminalPlugins,
        // The mouse and pastes stay the terminal's own. Colour is not
        // detected: SSH rarely forwards what detection reads, and every
        // terminal this runs in has truecolor.
        CrosstermPlugin::default()
            .mouse(false)
            .paste(false)
            .detect_color_depth(false),
    ));
    app.insert_resource(ColorDepth::TrueColor);
    let files = Files::new(folder);
    let online = Online::through(Keyed(files.folder()));
    app.insert_resource(match server {
        Some((server, code)) => online.to(&server, code),
        None => online,
    });
    app.insert_resource(Storage::new(files));
    app.add_plugins(GamePlugin {
        rules: Rules::standard(),
        lag,
        seed: seed(),
    });
    app.add_systems(Last, ring);
    app.run().report()
}

/// Rings the terminal's bell, for which plurimus has no request. It draws once the systems
/// have run, so this never lands in the middle of a picture.
fn ring(mut bells: MessageReader<Bell>) {
    if bells.read().count() > 0 {
        let mut out = io::stdout().lock();
        // Whether anybody can hear it is not for the game to know.
        let _ = out.write_all(b"\x07").and_then(|()| out.flush());
    }
}

/// A seed from the clock, so each run deals differently. A clock before 1970
/// always gives the same one.
fn seed() -> u64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |since| since.as_nanos() as u64)
}

fn print(text: &str) -> ExitCode {
    match writeln!(io::stdout(), "{text}") {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}
