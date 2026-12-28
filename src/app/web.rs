//! The launcher for a page.

use std::process::ExitCode;
use std::time::Duration;

use bevy_app::App;
use plurimus::TerminalPlugins;
use plurimus::backend::web::{GridFit, WebPlugin};

use super::args::lag_in_query;
use super::fit::font_px;
use crate::audio::AudioPlugin;
use crate::game::{GamePlugin, Item, MINIMUM, Shelf, Storage};
use crate::sim::Rules;

/// The font the page declares.
const FONT: &str = "Unscii";

/// Starts the game on the page's canvas and returns at once: the browser
/// calls each frame from then on. The game is sized once, for the window as it is
/// now.
///
/// `?lag=150` in the page's address plays as if on a server that many milliseconds
/// away, there and back.
///
/// # Panics
///
/// Panics when the page has no WebGL2 to draw with. The page checks for it
/// before it loads the game.
pub fn run() -> ExitCode {
    let mut app = App::new();
    app.add_plugins((
        AudioPlugin,
        TerminalPlugins,
        WebPlugin::new().font(FONT).fit(fit()),
    ));
    app.insert_resource(Storage::new(PageStorage));
    app.add_plugins(GamePlugin {
        rules: Rules::standard(),
        lag: lag(),
        seed: seed(),
    });
    app.run();
    ExitCode::SUCCESS
}

/// The page's own storage, which lasts until its visitor clears it. A browser may
/// refuse it, and then nothing is kept.
#[derive(Debug)]
struct PageStorage;

impl PageStorage {
    fn open() -> Option<web_sys::Storage> {
        web_sys::window()?.local_storage().ok()?
    }

    /// The other pages of a site share its storage, so the name says whose it is.
    fn key(item: Item) -> String {
        format!("sapien/{}", item.name())
    }
}

impl Shelf for PageStorage {
    fn read(&self, item: Item) -> Option<Vec<u8>> {
        let text = Self::open()?.get_item(&Self::key(item)).ok()??;
        let text = web_sys::window()?.atob(&text).ok()?;
        text.chars().map(|char| u8::try_from(char).ok()).collect()
    }

    fn write(&mut self, item: Item, bytes: &[u8]) -> bool {
        let text: String = bytes.iter().copied().map(char::from).collect();
        let written = web_sys::window().and_then(|window| {
            let text = window.btoa(&text).ok()?;
            Self::open()?.set_item(&Self::key(item), &text).ok()
        });
        written.is_some()
    }

    fn clear(&mut self, item: Item) {
        if let Some(storage) = Self::open() {
            // It fails only where nothing could be kept.
            let _ = storage.remove_item(&Self::key(item));
        }
    }
}

/// The font's size for the window as it is now, or plurimus's own choice when the
/// browser doesn't say how large that is.
fn fit() -> GridFit {
    let size = web_sys::window().and_then(|window| {
        let width = window.inner_width().ok()?.as_f64()?;
        let height = window.inner_height().ok()?.as_f64()?;
        let ratio = window.device_pixel_ratio();
        Some(font_px((width, height), ratio))
    });
    size.map_or(GridFit::Cells(MINIMUM.0, MINIMUM.1), GridFit::Px)
}

/// A seed from the time the page loaded, so each load deals differently.
fn seed() -> u64 {
    web_sys::window()
        .and_then(|window| window.performance())
        .map_or(0, |clock| (clock.time_origin() * 1000.0) as u64)
}

/// How far away the page's address asks the game to be.
fn lag() -> Duration {
    let query = web_sys::window().and_then(|window| window.location().search().ok());
    lag_in_query(&query.unwrap_or_default())
}
