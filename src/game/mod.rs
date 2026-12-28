//! Everything on screen: a Bevy plugin that shows the rules' game through
//! plurimus and turns keys into the rules' inputs. No rule lives here.

mod art;
mod auction;
mod bands;
mod beacon;
mod bell;
mod canvas;
mod clock;
mod colony;
mod cue;
mod cursors;
mod entries;
mod faces;
mod hud;
mod hunt;
mod input;
mod intro;
mod land;
mod layout;
mod letters;
mod look;
mod lounge;
mod manual;
mod menu;
mod news;
mod notice;
mod online;
mod overlay;
mod paint;
mod panel;
mod parade;
mod pause;
mod paw;
mod phrases;
mod play;
mod port;
mod portrait;
mod report;
mod rows;
mod save;
mod scenes;
mod settings;
mod shelf;
mod ship;
mod sketch;
mod sprite;
mod summary;
#[cfg(test)]
mod tests;
mod title;
mod walkers;
mod whispers;
mod words;

use std::time::Duration;

use bevy_app::{App, Plugin, PreUpdate, Update};
use bevy_ecs::schedule::common_conditions::not;
use bevy_ecs::schedule::{IntoScheduleConfigs, ScheduleConfigs};
use bevy_ecs::system::ScheduleSystem;
use plurimus::render::CameraSystems;
use plurimus::sprite::Plugin2d;

use crate::sim::Rules;

pub use bell::Bell;
pub use cue::{Cue, Effect, Music, Tune};
pub use layout::{LARGE, MINIMUM};
pub use online::{Online, Opener};
pub use shelf::{Item, Shelf, Storage};

/// The game on screen. Add it after plurimus's `TerminalPlugins`, and add a
/// backend to see it.
#[derive(Debug, Clone)]
pub struct GamePlugin {
    /// The rules to play by.
    pub rules: Rules,
    /// How far away the server is on which a game is played, there and back, to try out
    /// how that is. Zero for a game that is here.
    pub lag: Duration,
    /// What decides everything left to chance. The same seed and the same
    /// keys give the same game.
    pub seed: u64,
}

impl Plugin for GamePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(Plugin2d);
        install(app, self);
        // Between the window's size settling and plurimus resolving what each
        // camera and widget covers, so a resize is laid out in its own frame.
        app.add_systems(
            PreUpdate,
            (
                layout::resize,
                (layout::frame_world, bands::frame, hud::arrange),
            )
                .chain()
                .after(CameraSystems::SyncSize)
                .before(CameraSystems::PropagateCameras),
        );
        app.add_systems(
            Update,
            (
                (
                    pause::on_focus_lost,
                    input::read_keys,
                    (settings::lasting::keep, online::kept::keep),
                )
                    .chain(),
                (online::wait, play_on(), save::keep.run_if(menu::playing)).chain(),
                (menu::count, intro::tell).chain(),
                (phrases::hear, bell::ring),
                (cue::wake, notice::notice, cue::score).chain(),
                (
                    layout::show,
                    colony::draw_map,
                    (whispers::draw, beacon::draw),
                    (cursors::draw, cursors::draw_sale),
                    (walkers::draw_cat, walkers::draw_human).chain(),
                    (hunt::draw_runners, hunt::draw_marks, scenes::cast::draw),
                    (port::draw, port::label),
                    auction::draw(),
                    (clock::draw, paw::draw),
                    summary::draw,
                    intro::draw,
                    (title::draw, entries::draw, panel::draw, lounge::draw()),
                    (ship::draw_ship, ship::draw_ground, ship::draw_walk_out),
                    (hud::write_lines, hud::update_notice, bands::draw),
                    (overlay::announce, overlay::count_down, overlay::draw).chain(),
                    phrases::draw,
                    portrait::draw.after(overlay::draw),
                    manual::draw,
                ),
                hud::rest,
            )
                .chain(),
        );
    }
}

/// What passes only while the game goes on: the keys' way to the rules, the
/// ticks, and what comes of them. One that is far away goes on whatever is open and
/// however small the window is.
fn play_on() -> ScheduleConfigs<ScheduleSystem> {
    (
        input::send.run_if(pause::hears),
        input::stand.run_if(not(pause::hears)),
        play::advance,
        look::tire,
        hunt::mark,
        cue::give,
        news::note,
    )
        .chain()
        .run_if(menu::playing)
        .run_if(pause::goes_on)
}

/// Each part's resources and sprites.
fn install(app: &mut App, plugin: &GamePlugin) {
    art::install(app);
    play::install(app, plugin);
    input::install(app);
    look::install(app);
    menu::install(app);
    pause::install(app);
    cue::install(app);
    bell::install(app);
    layout::install(app);
    colony::install(app);
    whispers::install(app);
    beacon::install(app);
    cursors::install(app);
    walkers::install(app);
    hunt::install(app);
    scenes::cast::install(app);
    save::install(app);
    online::install(app);
    port::install(app);
    ship::install(app);
    auction::install(app);
    clock::install(app);
    paw::install(app);
    summary::install(app);
    title::install(app);
    intro::install(app);
    lounge::install(app);
    portrait::install(app);
    entries::install(app);
    settings::install(app);
    panel::install(app);
    news::install(app);
    hud::install(app);
    bands::install(app);
    overlay::install(app);
    phrases::install(app);
    manual::install(app);
}
