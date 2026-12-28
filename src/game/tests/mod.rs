//! The game layer's tests, on a headless app: keys in, the rules' view and
//! the composed frame out.

mod again;
mod art;
mod auction;
mod bell;
mod campaign;
mod cast;
mod cue;
mod disasters;
mod edges;
mod ending;
mod events;
mod far;
mod form;
mod intro;
mod layout;
mod look;
mod lounge;
mod manual;
mod music;
mod online;
mod opening;
mod pause;
mod paw;
mod phrases;
mod pictures;
mod port;
mod portrait;
mod quick;
mod reveal;
mod round;
mod sale;
mod saves;
mod scenes;
mod strangers;
mod summary;
mod title;
mod unrest;
mod uprising;
mod wording;
mod worlds;

use std::time::Duration;

use bevy_app::{App, AppExit};
use bevy_ecs::prelude::{In, With};
use bevy_time::TimeUpdateStrategy;
use bevy_transform::components::Transform;
use plurimus::TerminalPlugins;
use plurimus::bevy_input::ButtonState;
use plurimus::bevy_input::keyboard::{Key, KeyCode};
use plurimus::input::{InputCapabilities, KeyModifiers, TerminalInput};
use plurimus::ratatui_core::layout::Rect;
use plurimus::ratatui_core::style::Color;
use plurimus::terminal::TerminalSize;
use plurimus::testing::{
    character, composed_buffer, composed_frame, press_key, write_key, write_repeat,
};

use super::art::{
    Art, CAT_OUTSIDE, CAT_WALK, HUMAN_OUTSIDE, HUMAN_WALK, JOB_ICONS, MOUND, PORT, RIVER, SHIP,
};
use super::bands::Lettering;
use super::colony::map_rows;
use super::cue::Sound;
use super::input::HeldWalkKeys;
use super::layout::{BAND, Layout, Screen, screen_layout};
use super::letters;
use super::menu::Menu;
use super::overlay::Boxed;
use super::pause::{Open, Row, rows};
use super::play::{Play, SEAT, TICK};
use super::sprite::{self, CLEAR, SpriteSize};
use super::walkers::CAT;
use super::{GamePlugin, MINIMUM};
use crate::sim::{
    Calms, Cat, Direction, Event, Good, Input, Market, Mood, Phase, Place, Plot, PlotId, Position,
    Rules, SEATS, SUBPIXELS, SeatId, Stage, Suit, Terrain, Turn, View, Worker, WorldId,
};
use plurimus::sprite::PixelBlock;

/// The smallest large window: every sprite as drawn, and text in our letters.
const LARGE: TerminalSize = TerminalSize::new(super::LARGE.0, super::LARGE.1);
const SMALLEST: TerminalSize = TerminalSize::new(MINIMUM.0, MINIMUM.1);

/// An app with no backend, one frame in, where every frame lasts one tick.
fn app_with_lag(lag: Duration) -> App {
    sized_app(lag, SMALLEST)
}

fn sized_app(lag: Duration, size: TerminalSize) -> App {
    seeded_app(lag, size, 7)
}

fn seeded_app(lag: Duration, size: TerminalSize, seed: u64) -> App {
    ruled_app(Rules::standard(), lag, size, seed)
}

fn ruled_app(rules: Rules, lag: Duration, size: TerminalSize, seed: u64) -> App {
    let mut app = landing_app(rules, lag, size, seed);
    // A window too small holds the game, so the ship lands once it grows.
    if size.cols >= MINIMUM.0 && size.rows >= MINIMUM.1 {
        land(&mut app);
    }
    app
}

/// An app whose ship has yet to land.
fn landing_app(rules: Rules, lag: Duration, size: TerminalSize, seed: u64) -> App {
    let mut app = title_app(rules, lag, size, seed);
    launch(&mut app);
    app
}

/// An app on its title screen.
fn title_app(rules: Rules, lag: Duration, size: TerminalSize, seed: u64) -> App {
    started(App::new(), rules, lag, (size, seed))
}

/// `app` on its title screen, with whatever a launcher would have put in it.
fn started(mut app: App, rules: Rules, lag: Duration, (size, seed): (TerminalSize, u64)) -> App {
    app.add_plugins((TerminalPlugins, GamePlugin { rules, lag, seed }));
    app.insert_resource(size);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(TICK));
    app.update();
    app
}

fn open(app: &App) -> Open {
    *app.world().resource::<Open>()
}

fn menu(app: &App) -> Menu {
    *app.world().resource::<Menu>()
}

fn sound(app: &App) -> Sound {
    *app.world().resource::<Sound>()
}

/// Whether the title is up.
fn is_title(app: &App) -> bool {
    matches!(app.world().resource::<Menu>(), Menu::Title(_))
}

/// Launches from the title in the first suit and race.
fn launch(app: &mut App) {
    for _ in ["title", "suit", "race"] {
        press_key(app, character(' '));
    }
}

/// Skips the landing, as one person may, so the game waits at its first
/// table.
fn land(app: &mut App) {
    press_key(app, character(' '));
    run_until(app, |phase| matches!(phase, Phase::Standings { .. }));
}

/// Leaves the game by the pause box, and waits for the title's menu.
fn leave(app: &mut App) {
    press_key(app, Key::Escape);
    mark(app, Row::Title);
    press_key(app, character(' '));
    updates(app, 50);
}

/// Marks a row of the pause box, and returns how far down it is.
fn mark(app: &mut App, row: Row) -> usize {
    let mut rows = rows(app.world().resource::<Play>()).into_iter();
    let at = rows.position(|own| own == row).expect("the box has it");
    for _ in 0..at {
        press_key(app, Key::ArrowDown);
    }
    assert_eq!(open(app), Open::Pause(at));
    at
}

/// Goes on from the table, and past the lift-off after the first.
pub fn leave_table(app: &mut App) {
    press_key(app, character(' '));
    run_until(app, |phase| !matches!(phase, Phase::Standings { .. }));
    if matches!(view(app).phase, Phase::Departure(_)) {
        press_key(app, character(' '));
        run_until(app, |phase| !matches!(phase, Phase::Departure(_)));
    }
}

pub fn app() -> App {
    app_with_lag(Duration::ZERO)
}

/// A map that stays the same however worlds are laid out: a river down the
/// third column, marks round it, and a plot or two for every trader.
fn sample_map() -> Vec<Plot> {
    const TERRAIN: &str = "H.~..M..H.M~....HMM.~.P..H...~...M..HM~..M..H";
    const OWNED: [(u8, u8, u8, Good, u8); 5] = [
        (2, 1, 0, Good::Rations, 4),
        (1, 3, 1, Good::Power, 3),
        (7, 1, 2, Good::Alloy, 5),
        (6, 3, 3, Good::Nepeta, 2),
        (5, 4, 0, Good::Power, 0),
    ];
    let mut plots: Vec<Plot> = TERRAIN
        .chars()
        .map(|kind| Plot {
            terrain: match kind {
                '~' => Some(Terrain::Fertile),
                'H' => Some(Terrain::Hills),
                'M' => Some(Terrain::Mixed),
                'P' => None,
                _ => Some(Terrain::Flat),
            },
            owner: None,
            human: None,
            produced: 0,
            richness: None,
        })
        .collect();
    for (column, row, seat, job, produced) in OWNED {
        let plot = &mut plots[usize::from(PlotId::at(column, row).0)];
        (plot.owner, plot.human, plot.produced) =
            (Some(SeatId(seat)), Some(Worker::new(job)), produced);
    }
    let upgraded = plots[usize::from(PlotId::at(7, 1).0)].human.as_mut();
    upgraded.unwrap().upgrades = 1;
    plots
}

fn view(app: &App) -> View {
    app.world().resource::<Play>().view().clone()
}

fn market(app: &App) -> Market {
    let play = app.world().resource::<Play>();
    play.market().cloned().expect("an auction is on")
}

fn your_turn(app: &App) -> Turn {
    match view(app).phase {
        Phase::Turn(turn) if turn.seat == SEAT => turn,
        other => panic!("not your turn: {other:?}"),
    }
}

/// Runs a frame, or presses Space once an event or a harvest waits for that.
fn play_frame(app: &mut App) {
    if view(app).phase.is_pause() {
        press_key(app, character(' '));
    } else {
        app.update();
    }
}

/// Runs until the phase is one that `is_it`, going on from events and harvests.
pub fn run_until(app: &mut App, is_it: impl Fn(&Phase) -> bool) {
    let mut frames = 0;
    while !is_it(&view(app).phase) {
        play_frame(app);
        frames += 1;
        assert!(frames < 6000, "stuck in {:?}", view(app).phase);
    }
}

/// Runs until lines move in an auction or a sale.
fn run_to_bidding(app: &mut App) {
    run_until(
        app,
        |phase| matches!(phase, Phase::Auction(it) if matches!(it.stage, Stage::Auction(_))),
    );
}

/// The colour the bottom line is in, in the smallest window.
fn line_colour(app: &App) -> Color {
    composed_buffer(app).cell((0, 41)).unwrap().fg
}

/// Where in the base your cat is.
fn indoors(app: &App) -> Position {
    match your_turn(app).place {
        Place::Port(at) => at,
        outside @ Place::Map(_) => panic!("{outside:?}"),
    }
}

/// Holds a key on your turn until the cat is out on the map.
fn walk_out(app: &mut App, key: Key) {
    write_key(app, key.clone());
    run_until(
        app,
        |phase| matches!(phase, Phase::Turn(turn) if matches!(turn.place, Place::Map(_))),
    );
    write_release(app, key);
    app.update();
}

/// The colour of the brow of the trader who is first, as the summary has it.
fn first_brow(app: &App) -> Color {
    let view = view(app);
    let first = view.colony.ranking()[0];
    let palette = Art::standard().cat_palette(view.colony.cats[usize::from(first.0)]);
    palette.iter().find(|(part, _)| *part == 'f').unwrap().1
}

pub(in crate::game) fn hull() -> Color {
    let art = Art::standard();
    let hull = art.ship.iter().find(|(ink, _)| *ink == 'h').unwrap().1;
    hull.into()
}

fn suit(seat: usize) -> Color {
    Art::standard().suits[seat].colour.into()
}

/// Opens a round and runs it until it is your turn.
fn until_your_turn(app: &mut App) {
    leave_table(app);
    run_until(
        app,
        |phase| matches!(phase, Phase::Turn(turn) if turn.seat == SEAT),
    );
}

/// Opens a round and runs it until it is a rival's turn.
fn until_a_rivals_turn(app: &mut App) {
    leave_table(app);
    run_until(
        app,
        |phase| matches!(phase, Phase::Turn(turn) if turn.seat != SEAT),
    );
}

/// Opens a round and leaves it at its table, with nothing pressed on the way.
fn play_round(app: &mut App) {
    leave_table(app);
    run_until(app, |phase| matches!(phase, Phase::Auction(_)));
    run_until(app, |phase| matches!(phase, Phase::Standings { .. }));
}

/// Queues a key's release. Plurimus's test tools queue presses and repeats
/// but no release on its own, so this goes through the sink a backend uses.
fn write_release(app: &mut App, key: Key) {
    fn release(In(key): In<Key>, mut input: TerminalInput) {
        input.key(key, ButtonState::Released, false, KeyModifiers::default());
    }
    app.world_mut()
        .run_system_cached_with(release, key)
        .expect("a key was pressed first, so the window exists");
}

/// Holds Ctrl+C by hand: the exit message is gone by the time a whole chord has
/// been pressed and released.
fn hold_ctrl_c(app: &mut App) {
    for key in [Key::Control, character('c')] {
        write_key(app, key);
        app.update();
    }
}

/// Makes the terminal one that does or does not report key releases.
fn reports_releases(app: &mut App, does: bool) {
    let mut capabilities = app.world_mut().resource_mut::<InputCapabilities>();
    capabilities.key_release = does;
}

fn updates(app: &mut App, frames: u32) {
    for _ in 0..frames {
        app.update();
    }
}

/// The colour of one pixel of the world view, y counted in halfblock rows.
/// In the smallest window the view starts on the second row, at the left edge.
fn pixel(app: &App, x: u16, y: u16) -> Color {
    let world = world_view(app);
    let cell = composed_buffer(app)
        .cell((world.x + x, world.y + y / 2))
        .expect("the pixel is inside the frame");
    match (cell.symbol(), y % 2) {
        ("▀", 0) | ("▄", 1) => cell.fg,
        _ => cell.bg,
    }
}

/// Whether the box over the map says `text`, at either size.
fn on_the_box(app: &mut App, text: &str) -> bool {
    let mut boxes = app.world_mut().query_filtered::<&PixelBlock, With<Boxed>>();
    let sprite = boxes.single(app.world()).unwrap();
    let in_letters = ['b', 'd']
        .into_iter()
        .any(|ink| contains(&sprite.rows, text, ink, 'k'));
    in_letters || composed_frame(app).contains(text)
}

/// The colour of `plot` at a place inside it, in the rules' pixels.
fn pixel_on(app: &App, plot: PlotId, (x, y): (u16, u16)) -> Color {
    let side = screen(app).plot;
    let at = |place: u8, within: u16| u16::from(place) * side + within * side / 16;
    pixel(app, at(plot.column(), x), at(plot.row(), y))
}

/// Whether the lines say `text`: as text, or in a large window in the bands'
/// letters.
fn says(app: &mut App, text: &str) -> bool {
    let mut bands = app.world_mut().query::<(&Lettering, &PixelBlock)>();
    let in_letters = bands.iter(app.world()).any(|(_, sprite)| {
        let inks = ['b', 'd', 's'];
        inks.into_iter()
            .any(|ink| contains(&sprite.rows, text, ink, CLEAR))
    });
    in_letters || composed_frame(app).contains(text)
}

/// Whether the letters of `text`, in `ink` on `ground`, are somewhere in
/// `rows`.
pub(in crate::game) fn contains(rows: &[String], text: &str, ink: char, ground: char) -> bool {
    has(rows, letters::rows(text), ink, ground)
}

/// The same for letters that are drawn already, of either alphabet.
fn has(rows: &[String], drawn: Vec<String>, ink: char, ground: char) -> bool {
    let wanted = letters::inked(drawn, ink);
    let wanted: Vec<_> = wanted
        .iter()
        .map(|row| row.replace(CLEAR, &ground.to_string()))
        .collect();
    rows.windows(letters::HEIGHT).any(|window| {
        let first = window[0].match_indices(&wanted[0]).map(|(at, _)| at);
        first.into_iter().any(|at| {
            let row =
                |(have, want): (&String, &String)| have.get(at..at + want.len()) == Some(want);
            window.iter().zip(&wanted).all(row)
        })
    })
}

/// The layout of the window.
fn screen(app: &App) -> Layout {
    let screen = app.world().resource::<Screen>().0;
    screen.expect("the window fits")
}

/// The pixels of the world view that a sprite covers, all of which are in it.
fn covered(layout: &Layout, sprite: &PixelBlock, at: &Transform) -> Rect {
    let ((width, height), view) = (sprite::size(&sprite.rows), layout.pixels());
    let left = at.translation.x + view.0 as f32 / 2.0 - (width / 2) as f32;
    let top = view.1 as f32 / 2.0 - at.translation.y - (height / 2) as f32;
    assert!(left >= 0.0 && top >= 0.0, "{left}, {top}");
    let covers = Rect::new(left as u16, top as u16, width as u16, height as u16);
    assert!(covers.right() as usize <= view.0 && covers.bottom() as usize <= view.1);
    covers
}

/// The cells of the world view.
fn world_view(app: &App) -> Rect {
    screen(app).world
}

/// A window whose plots are `plot` pixels, and whose world view is filled.
pub(in crate::game) fn window(plot: u16) -> TerminalSize {
    let line = if plot >= 32 { BAND } else { 1 };
    TerminalSize::new(9 * plot, (5 * plot).div_ceil(2) + 2 * line)
}

#[test]
fn holding_a_key_walks_the_cat_and_letting_go_stops_it() {
    let mut app = app();
    until_your_turn(&mut app);
    let start = indoors(&app).x;

    write_key(&mut app, Key::ArrowRight);
    updates(&mut app, 4);
    assert_eq!(view(&app).walking, Some(Direction::East));
    let speed = i32::from(Rules::standard().walk_speed);
    let walked = indoors(&app).x;
    assert_eq!(walked, start + 4 * speed);

    write_release(&mut app, Key::ArrowRight);
    updates(&mut app, 4);
    assert_eq!(view(&app).walking, None);
    assert_eq!(indoors(&app).x, walked);
}

#[test]
fn space_stops_the_cat_where_a_terminal_sends_no_releases() {
    let after_space = |does| {
        let mut app = app();
        reports_releases(&mut app, does);
        write_key(&mut app, Key::ArrowRight);
        updates(&mut app, 2);
        assert_eq!(view(&app).walking, Some(Direction::East));
        write_key(&mut app, character(' '));
        updates(&mut app, 2);
        view(&app).walking
    };
    assert_eq!(after_space(false), None);
    assert_eq!(after_space(true), Some(Direction::East));
}

#[test]
fn a_key_repeat_does_not_restart_or_outlive_the_hold() {
    let mut app = app();
    write_key(&mut app, Key::ArrowDown);
    app.update();
    write_repeat(&mut app, Key::ArrowDown);
    app.update();
    assert_eq!(view(&app).walking, Some(Direction::South));
    write_release(&mut app, Key::ArrowDown);
    updates(&mut app, 2);
    assert_eq!(view(&app).walking, None);
}

#[test]
fn the_letter_keys_walk_like_the_arrows() {
    for (letter, direction) in [
        ('w', Direction::North),
        ('a', Direction::West),
        ('s', Direction::South),
        ('d', Direction::East),
    ] {
        let mut app = app();
        write_key(&mut app, character(letter));
        updates(&mut app, 2);
        assert_eq!(view(&app).walking, Some(direction), "{letter}");
    }
}

#[test]
fn the_newest_held_key_wins_its_axis_and_two_axes_make_a_diagonal() {
    let mut held = HeldWalkKeys::default();
    assert_eq!(held.direction(), None);
    held.press(KeyCode::ArrowRight);
    held.press(KeyCode::ArrowUp);
    assert_eq!(held.direction(), Some(Direction::NorthEast));
    held.press(KeyCode::KeyA);
    assert_eq!(held.direction(), Some(Direction::NorthWest));
    held.release(KeyCode::KeyA);
    assert_eq!(held.direction(), Some(Direction::NorthEast));
    held.press(KeyCode::ArrowUp);
    held.release(KeyCode::ArrowUp);
    assert_eq!(held.direction(), Some(Direction::East));
    held.press(KeyCode::KeyQ);
    assert_eq!(held.direction(), Some(Direction::East));
}

#[test]
fn a_long_frame_runs_five_ticks_and_drops_the_rest() {
    let mut play = Play::new(Rules::standard(), 7, crate::sim::Cat::default());
    play.run_frame(Duration::from_secs(10));
    assert_eq!(play.view().tick, 5);
    play.run_frame(Duration::ZERO);
    play.run_frame(Duration::ZERO);
    assert_eq!(play.view().tick, 6);
}

#[test]
fn ctrl_c_quits_and_neither_letter_does_alone() {
    let mut app = app();
    press_key(&mut app, character('c'));
    assert_eq!(app.should_exit(), None);
    press_key(&mut app, character('q'));
    assert_eq!(app.should_exit(), None);

    let mut app = self::app();
    hold_ctrl_c(&mut app);
    assert_eq!(app.should_exit(), Some(AppExit::Success));
}

/// Each seat in the suit of its number.
fn in_order() -> [Cat; SEATS] {
    Suit::ALL.map(|suit| Cat {
        suit,
        ..Cat::default()
    })
}

#[test]
fn the_map_has_its_port_river_mounds_and_owned_plots() {
    let layout = screen_layout(MINIMUM.0, MINIMUM.1).unwrap();
    let rows = map_rows(&layout, WorldId::default(), &sample_map(), in_order());
    insta::assert_snapshot!(rows.join("\n"));
}

#[test]
fn an_owner_s_plots_are_outlined_in_the_suit_they_wear() {
    let layout = screen_layout(MINIMUM.0, MINIMUM.1).unwrap();
    let inks = |cats: [Cat; SEATS]| {
        let rows = map_rows(&layout, WorldId::default(), &sample_map(), cats).concat();
        ['0', '1'].map(|ink| rows.matches(ink).count())
    };
    let mut swapped = in_order();
    swapped.swap(0, 1);
    let [red, blue] = inks(in_order());
    assert_ne!(red, blue);
    assert_eq!(inks(swapped), [blue, red]);
}

#[test]
fn the_map_is_drawn_in_the_art_s_colours() {
    let mut app = app();
    leave_table(&mut app);
    let art = Art::standard();
    let plots = view(&app).colony.plots;
    let river = plots
        .iter()
        .position(|plot| plot.terrain == Some(Terrain::Fertile));
    let river = river.unwrap() as u16;
    assert_eq!(
        pixel(&app, river * 16 + 12, 0),
        art.field(WorldId::default()).mark.into()
    );
    assert_eq!(
        pixel(&app, 13, 1),
        art.field(WorldId::default()).ground.into()
    );
    // The port stands on the middle plot, once every box is off it.
    write_key(&mut app, Key::ArrowLeft);
    updates(&mut app, 40);
    let door = art.port.iter().find(|(ink, _)| *ink == 'd').unwrap().1;
    assert_eq!(pixel(&app, 72, 43), door.into());
}
