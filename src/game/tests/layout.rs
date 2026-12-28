//! The layout's tests: where the world view and its two lines sit at every
//! window size, the screen following a resize, and the hold in a window that
//! is too small.

use std::time::Duration;

use bevy_app::{App, AppExit};
use bevy_ecs::prelude::With;
use plurimus::bevy_input::keyboard::Key;
use plurimus::ratatui_core::layout::{Position, Rect};
use plurimus::ratatui_core::style::Color;
use plurimus::terminal::TerminalSize;
use plurimus::testing::{character, composed_buffer, composed_frame, press_key, write_key};

use super::{
    LARGE, SMALLEST, contains, hold_ctrl_c, in_order, leave_table, sample_map, says, screen,
    sized_app, suit, title_app, until_a_rivals_turn, until_your_turn, updates, view, walk_out,
    window,
};
use crate::game::art::Art;
use crate::game::bands::{Band, Lettering};
use crate::game::colony::map_rows;
use crate::game::layout::{Layout, MINIMUM, screen_layout};
use crate::game::overlay::Boxed;
use crate::game::sprite::{CLEAR, SpriteSize};
use crate::sim::{Direction, Rules, WorldId};
use plurimus::sprite::PixelBlock;

#[test]
fn the_smallest_window_is_the_map_and_its_two_lines() {
    assert_eq!(MINIMUM, (144, 42));
    let expected = Layout {
        top: Rect::new(0, 0, 144, 1),
        world: Rect::new(0, 1, 144, 40),
        bottom: Rect::new(0, 41, 144, 1),
        plot: 16,
    };
    assert_eq!(screen_layout(144, 42), Some(expected));
    for (columns, rows) in [(143, 42), (144, 41), (0, 0), (u16::MAX, 10), (10, u16::MAX)] {
        assert_eq!(screen_layout(columns, rows), None, "{columns} x {rows}");
    }
}

#[test]
fn plots_grow_to_fill_the_window_and_sprites_step_up_with_the_bands() {
    for (columns, rows, plot, sprites) in [
        (180, 48, 18, SpriteSize::Half),
        (193, 55, 21, SpriteSize::Half),
        (144, 90, 16, SpriteSize::Half),
        (287, 82, 31, SpriteSize::Half),
        // Plots of 32 between two lines, but not between two bands.
        (288, 82, 31, SpriteSize::Half),
        (400, 91, 31, SpriteSize::Half),
        (287, 92, 31, SpriteSize::Half),
        (288, 92, 32, SpriteSize::Full),
        (480, 130, 47, SpriteSize::Full),
    ] {
        let layout = screen_layout(columns, rows).unwrap();
        assert_eq!(layout.plot, plot, "{columns} x {rows}");
        assert_eq!(layout.sprites(), sprites, "{columns} x {rows}");
        assert_eq!(layout.is_large(), sprites == SpriteSize::Full);
        let line = if layout.is_large() { 6 } else { 1 };
        assert_eq!([layout.top.height, layout.bottom.height], [line, line]);
    }
    assert_eq!(crate::game::LARGE, (288, 92));
}

#[test]
fn the_screen_sits_in_the_middle_of_a_window_of_any_shape() {
    for columns in (144..=600).step_by(7) {
        for rows in 42..=180 {
            let layout = screen_layout(columns, rows).unwrap();
            let (top, world, bottom) = (layout.top, layout.world, layout.bottom);
            let window = format!("{columns} x {rows}");
            assert_eq!(world.width, 9 * layout.plot, "{window}");
            assert_eq!(world.height, (5 * layout.plot).div_ceil(2), "{window}");
            let line = top.height;
            assert_eq!(top, Rect::new(world.x, world.y - line, world.width, line));
            assert_eq!(
                bottom,
                Rect::new(world.x, world.bottom(), world.width, line)
            );
            // Level to within the odd cell, which goes right or below.
            let (left, right) = (world.x, columns - world.right());
            let (above, below) = (top.y, rows - bottom.bottom());
            assert!(right - left <= 1, "{window}: {left} left, {right} right");
            assert!(below - above <= 1, "{window}: {above} above, {below} below");
            // One side is full: a larger plot would not fit, unless it would
            // be large and the bands don't.
            let spare = (
                columns - world.width,
                (rows - 2 * line) * 2 - 5 * layout.plot,
            );
            let is_capped = layout.plot == 31;
            assert!(
                spare.0 < 9 || spare.1 < 5 || is_capped,
                "{window}: {spare:?}"
            );
        }
    }
}

#[test]
fn a_resize_redraws_the_screen_in_the_same_frame() {
    let mut app = sized_app(Duration::ZERO, TerminalSize::new(144, 42));
    app.insert_resource(TerminalSize::new(166, 90));
    app.update();
    let buffer = composed_buffer(&app);
    let symbol = |x, y| buffer.cell((x, y)).unwrap().symbol();
    assert_eq!([symbol(1, 24), symbol(2, 24)], [" ", "▀"]);
    assert_eq!([symbol(163, 66), symbol(164, 66)], ["▀", " "]);
    let frame = composed_frame(&app);
    let row_of = |text| frame.lines().position(|line| line.contains(text));
    assert_eq!(row_of(" SUMMARY "), Some(21));
    assert_eq!(row_of("Four traders, one colony."), Some(67));
}

#[test]
fn a_window_of_more_cells_than_16_bits_count_has_each_in_its_place() {
    let mut app = sized_app(Duration::ZERO, SMALLEST);
    leave_table(&mut app);
    app.insert_resource(TerminalSize::new(600, 170));
    app.update();
    let (layout, buffer) = (screen(&app), composed_buffer(&app));
    let is_drawn = |at: &Position| buffer[*at].symbol() != " ";
    assert!(layout.world.positions().all(|at| is_drawn(&at)));
    for band in [layout.top, layout.bottom] {
        assert!(band.positions().any(|at| is_drawn(&at)), "{band:?}");
    }
    let lines = [layout.top, layout.world, layout.bottom];
    let mut aside = (buffer.area.positions()).filter(|at| !lines.iter().any(|it| it.contains(*at)));
    assert_eq!(aside.find(is_drawn), None);
}

#[test]
fn the_map_fills_the_world_view_at_every_plot_size() {
    for plot in 16_usize..=70 {
        let window = window(plot as u16);
        let layout = screen_layout(window.cols, window.rows).unwrap();
        let rows = map_rows(&layout, WorldId::default(), &sample_map(), in_order());
        assert_eq!(rows.len(), (5 * plot).next_multiple_of(2), "{plot}");
        assert!(rows.iter().all(|row| row.len() == 9 * plot), "{plot}");
        // The river meets the top and bottom of every plot it runs through.
        for y in [0, plot - 1] {
            assert!(rows[y][2 * plot + 1..3 * plot].contains('m'), "{plot}");
        }
    }
}

#[test]
fn the_cat_keeps_its_place_on_the_plots_at_every_size() {
    let suit = suit(0);
    // Out of the port a cat stands two pixels east of it, its feet 12 down
    // the plot. Its suit is two and three halved pixels over them.
    for (columns, rows) in [(144, 42), (193, 55), (288, 82), (480, 130)] {
        let mut app = sized_app(Duration::ZERO, TerminalSize::new(columns, rows));
        until_your_turn(&mut app);
        walk_out(&mut app, Key::ArrowRight);
        let layout = screen_layout(columns, rows).unwrap();
        let factor = layout.sprites().factor() as u16;
        let feet = (layout.plot * 82 / 16, layout.plot * 44 / 16);
        let chest = feet.1 - 3 * factor;
        let cell = composed_buffer(&app)
            .cell((layout.world.x + feet.0, layout.world.y + chest / 2))
            .unwrap()
            .clone();
        assert!(cell.fg == suit || cell.bg == suit, "{columns}: {cell:?}");
    }
}

#[test]
fn halving_keeps_details_and_clears_stray_pixels() {
    // A detail wins its block, then the commonest letter, then the first.
    assert_eq!(SpriteSize::Half.rows("bbabbc\nbEaacb"), ["eab"]);
    // A lone pixel goes, and two stay.
    assert_eq!(SpriteSize::Half.rows("b.b.\n..b."), [".b"]);
    assert_eq!(SpriteSize::Full.rows("bE\n.b"), ["be", ".b"]);
}

#[test]
fn a_window_that_is_too_small_holds_the_game() {
    let mut app = sized_app(Duration::ZERO, TerminalSize::new(143, 60));
    let frame = composed_frame(&app);
    for line in [
        "The window is too small.",
        "needs 144 x 42 cells.",
        "This one has 143 x 60.",
        "press Ctrl+C to quit.",
    ] {
        assert!(frame.contains(line), "{line}: {frame}");
    }
    assert!(!frame.contains('▀'), "the world is not drawn: {frame}");
    assert!(!frame.contains("SUMMARY"), "nor the lines: {frame}");

    write_key(&mut app, Key::ArrowRight);
    updates(&mut app, 5);
    assert_eq!(view(&app).tick, 0, "no tick passes");
    assert_eq!(view(&app).walking, None, "and no key reaches the rules");

    hold_ctrl_c(&mut app);
    assert_eq!(app.should_exit(), Some(AppExit::Success));
}

#[test]
fn a_held_game_picks_up_where_it_was_when_the_window_grows() {
    let mut app = sized_app(Duration::ZERO, TerminalSize::new(180, 48));
    write_key(&mut app, Key::ArrowRight);
    updates(&mut app, 3);
    let before = view(&app);
    assert_eq!(before.walking, Some(Direction::East));

    app.insert_resource(TerminalSize::new(120, 40));
    updates(&mut app, 4);
    assert_eq!(view(&app), before);
    let frame = composed_frame(&app);
    assert!(
        !frame.contains('▀') && !frame.contains("Esc pause"),
        "{frame}"
    );

    app.insert_resource(TerminalSize::new(144, 72));
    app.update();
    assert_eq!(view(&app).tick, before.tick + 1);
    let frame = composed_frame(&app);
    assert!(frame.contains("SUMMARY") && frame.contains('▀'), "{frame}");
    assert!(!frame.contains("too small"), "{frame}");
}

#[test]
fn a_game_opened_in_a_small_window_shows_its_table_once_it_grows() {
    let mut app = sized_app(Duration::ZERO, TerminalSize::new(120, 40));
    app.insert_resource(TerminalSize::new(144, 42));
    app.update();
    super::land(&mut app);
    let grown = composed_buffer(&app).clone();
    let opened_large = sized_app(Duration::ZERO, TerminalSize::new(144, 42));
    assert_eq!(&grown, composed_buffer(&opened_large));
}

#[test]
fn a_large_window_has_its_lines_in_bands_of_letters() {
    let mut app = sized_app(Duration::ZERO, LARGE);
    updates(&mut app, 2);
    let frame = composed_frame(&app);
    assert!(!frame.contains("SUMMARY") && !frame.contains("credits"));
    assert!(says(&mut app, "SUMMARY") && says(&mut app, "Four traders, one colony."));
    let layout = screen_layout(LARGE.cols, LARGE.rows).unwrap();
    let buffer = composed_buffer(&app);
    for band in [layout.top, layout.bottom] {
        let cells =
            (band.y..band.bottom()).flat_map(|y| (band.x..band.right()).map(move |x| (x, y)));
        let mut symbols = cells.map(|at| buffer.cell(at).unwrap().symbol());
        assert!(
            symbols.any(|symbol| symbol == "▀" || symbol == "▄"),
            "{band:?}"
        );
    }
    // The purse has an icon for each good, in the goods' own inks.
    let mut bands = app.world_mut().query::<(&Lettering, &PixelBlock)>();
    let inks: String = bands
        .iter(app.world())
        .flat_map(|(_, it)| it.rows.concat().chars().collect::<Vec<_>>())
        .collect();
    assert!(['1', '2', '3', '4'].iter().all(|ink| inks.contains(*ink)));
}

#[test]
fn the_phase_of_a_turn_is_in_the_trader_s_colour() {
    let red = suit(0);
    for size in [SMALLEST, LARGE] {
        let mut app = sized_app(Duration::ZERO, size);
        until_your_turn(&mut app);
        updates(&mut app, 2);
        let mut bands = app.world_mut().query::<(&Lettering, &PixelBlock)>();
        let in_letters = bands.iter(app.world()).any(|(lettering, sprite)| {
            lettering.band == Band::Top && contains(&sprite.rows, "YOUR TURN", 's', CLEAR)
        });
        let buffer = composed_buffer(&app);
        let top = screen(&app).top;
        let in_text = (top.x..top.right())
            .map(|x| buffer.cell((x, top.y)).unwrap())
            .any(|cell| cell.symbol() == "Y" && cell.fg == red);
        assert_eq!(in_letters, size == LARGE, "{size:?}");
        assert_eq!(in_text, size != LARGE, "{size:?}");
    }
}

#[test]
fn a_change_of_speed_or_sound_shows_in_the_overlay_for_a_moment() {
    for size in [SMALLEST, LARGE] {
        let mut app = sized_app(Duration::ZERO, size);
        until_a_rivals_turn(&mut app);
        press_key(&mut app, character('f'));
        updates(&mut app, 2);
        assert!(overlay_says(&mut app, "Bots play at 2x.", size), "{size:?}");
        for said in ["No music.", "Sound off.", "Sound on.", "No music."] {
            press_key(&mut app, character('m'));
            updates(&mut app, 2);
            assert!(overlay_says(&mut app, said, size), "{said} {size:?}");
        }
        assert!(!overlay_says(&mut app, "Sound", size), "one at a time");
        updates(&mut app, 40);
        assert!(
            !overlay_says(&mut app, "No music.", size),
            "gone after a moment"
        );
    }
}

/// Whether the overlay shows `text`: as terminal text in a small window, and
/// in letters in a large one.
fn overlay_says(app: &mut App, text: &str, size: TerminalSize) -> bool {
    let mut boxes = app.world_mut().query_filtered::<&PixelBlock, With<Boxed>>();
    let sprite = boxes.single(app.world()).unwrap();
    if size != LARGE {
        assert!(sprite.rows.is_empty(), "no letters in a small window");
        return composed_frame(app).contains(text);
    }
    // The world view shows the overlay's letters, in a colour nothing else
    // there has during a bot's turn.
    let bright = Color::from(Art::standard().menu.prompt);
    let (world, buffer) = (screen(app).world, composed_buffer(app));
    let mut cells =
        (world.y..world.bottom()).flat_map(|y| (world.x..world.right()).map(move |x| (x, y)));
    let is_drawn = cells.any(|at| {
        let cell = buffer.cell(at).unwrap();
        cell.fg == bright || cell.bg == bright
    });
    is_drawn && contains(&sprite.rows, text, 'b', 'k')
}

#[test]
fn nothing_on_the_title_or_later_names_a_key() {
    for size in [SMALLEST, LARGE] {
        let mut app = title_app(Rules::standard(), Duration::ZERO, size, 7);
        updates(&mut app, 50);
        for text in ["WASD", "SPACE", "Space", "Esc", "Enter", "Copyright"] {
            assert!(!says(&mut app, text), "{text} at {size:?}");
        }
        let mut app = sized_app(Duration::ZERO, size);
        until_your_turn(&mut app);
        updates(&mut app, 2);
        for keys in ["Space", "Esc", "pause", "manual", "mute"] {
            assert!(!says(&mut app, keys), "{keys} at {size:?}");
        }
    }
}
