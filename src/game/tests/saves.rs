//! What is kept: the game, how it waits on the title and what comes back, and the
//! settings.

use std::sync::{Arc, Mutex};

use super::intro::leave_it;
use super::*;
use crate::bots::Temper;
use crate::game::menu::{Entry, entries};
use crate::game::settings::Settings;
use crate::game::{Item, Shelf, Storage};
use crate::host::{Kept, Player};
use crate::sim::{Clock, Difficulty, Lot, Mode};
use plurimus::testing::send_focus;

/// A shelf in memory, which several runs of the program can share.
#[derive(Debug, Clone, Default)]
pub(super) struct Drawer {
    items: Arc<Mutex<[Option<Vec<u8>>; 3]>>,
    /// What it can't keep.
    refused: Option<Item>,
}

impl Shelf for Drawer {
    fn read(&self, item: Item) -> Option<Vec<u8>> {
        self.items.lock().unwrap()[item as usize].clone()
    }

    fn write(&mut self, item: Item, bytes: &[u8]) -> bool {
        let is_kept = self.refused != Some(item);
        if is_kept {
            self.items.lock().unwrap()[item as usize] = Some(bytes.to_vec());
        }
        is_kept
    }

    fn clear(&mut self, item: Item) {
        self.items.lock().unwrap()[item as usize] = None;
    }
}

/// A run of the program that keeps its game in `drawer`, on its title.
pub(super) fn run_with(rules: Rules, drawer: &Drawer, size: TerminalSize) -> App {
    run_away(rules, drawer, size, Duration::ZERO)
}

/// The same, with new games as if on a server `lag` away.
pub(super) fn run_away(rules: Rules, drawer: &Drawer, size: TerminalSize, lag: Duration) -> App {
    let mut app = App::new();
    app.insert_resource(Storage::new(drawer.clone()));
    let mut app = started(app, rules, lag, (size, 7));
    leave_it(&mut app);
    updates(&mut app, 50);
    app
}

fn run(drawer: &Drawer) -> App {
    run_with(Rules::standard(), drawer, SMALLEST)
}

/// The same, at a new game's first table.
pub(super) fn play_with(rules: Rules, drawer: &Drawer) -> App {
    let mut app = run_with(rules, drawer, SMALLEST);
    launch(&mut app);
    land(&mut app);
    app
}

pub(super) fn play(drawer: &Drawer) -> App {
    play_with(Rules::standard(), drawer)
}

/// Settings that are none of the first ones.
const OTHERS: Settings = Settings {
    world: WorldId::Desert,
    difficulty: Difficulty::Ruthless,
    mode: Mode::Quick,
};

pub(super) fn game(app: &App) -> &Play {
    app.world().resource::<Play>()
}

/// Buys a human and walks off with it, and is still walking.
fn shop(app: &mut App) {
    until_your_turn(app);
    write_key(app, Key::ArrowUp);
    for _ in 0..40 {
        app.update();
        press_key(app, character(' '));
    }
}

#[test]
fn a_game_that_was_left_comes_back_as_it_was_and_held() {
    let drawer = Drawer::default();
    let mut app = play(&drawer);
    shop(&mut app);
    let (left, faces) = (view(&app), game(&app).faces().clone());
    assert!(left.walking.is_some());
    leave(&mut app);
    let title = Menu::Title(Entry::Continue);
    assert_eq!((menu(&app), open(&app)), (title, Open::Nothing));

    // In the same run and in the next one.
    for mut app in [app, run(&drawer)] {
        assert_eq!(menu(&app), title);
        let frame = composed_frame(&app);
        assert!(frame.contains("> CONTINUE <"), "{frame}");
        assert!(frame.contains("Temperate, round 1 of 9."), "{frame}");
        let ticks = game(&app).ticks();
        press_key(&mut app, character(' '));
        assert_eq!((menu(&app), open(&app)), (Menu::Playing, Open::Pause(0)));
        updates(&mut app, 5);
        assert_eq!(view(&app), left, "to the tick");
        assert_eq!(game(&app).faces(), &faces);
        let now = game(&app).ticks();
        assert_eq!(now, ticks + left.tick, "the clock never goes back");
        press_key(&mut app, Key::Enter);
        updates(&mut app, 2);
        assert_eq!(view(&app).walking, None, "nobody holds a key");
        assert!(view(&app).tick > left.tick);
    }
}

#[test]
fn a_clock_that_waits_for_a_first_key_still_does() {
    let drawer = Drawer::default();
    let mut app = play(&drawer);
    until_your_turn(&mut app);
    assert!(matches!(your_turn(&app).clock, Clock::Waiting(_)));
    leave(&mut app);
    press_key(&mut app, character(' '));
    press_key(&mut app, Key::Escape);
    updates(&mut app, 5);
    assert!(matches!(your_turn(&app).clock, Clock::Waiting(_)));
}

#[test]
fn a_run_that_ends_without_a_word_goes_on_from_where_the_phase_began() {
    let drawer = Drawer::default();
    let mut app = play(&drawer);
    leave_table(&mut app);
    let began = view(&app);
    assert!(matches!(began.phase, Phase::LandRush(_)));
    updates(&mut app, 60);
    drop(app);
    let mut app = run(&drawer);
    press_key(&mut app, character(' '));
    let again = view(&app);
    assert!(began.tick - again.tick <= 1, "{again:?}");
    assert!(matches!(again.phase, Phase::LandRush(_)));
}

#[test]
fn it_goes_on_from_the_turn_or_the_good_it_got_to() {
    let drawer = Drawer::default();
    let mut app = play(&drawer);
    leave_table(&mut app);
    let second = view(&app).colony.order[1];
    let turn = |play: &Play| play.acting() == Some(second);
    let power = |play: &Play| {
        let lot = play.market().map(|market| market.lot);
        lot == Some(Lot::Good(Good::Power))
    };
    let parts: [&dyn Fn(&Play) -> bool; 2] = [&turn, &power];
    for is_there in parts {
        while !is_there(game(&app)) {
            play_frame(&mut app);
        }
        let began = view(&app).tick;
        updates(&mut app, 30);
        drop(app);
        app = run(&drawer);
        press_key(&mut app, character(' '));
        assert!(is_there(game(&app)));
        assert_eq!(view(&app).tick, began);
        press_key(&mut app, Key::Escape);
    }
}

#[test]
fn every_way_out_keeps_the_game_to_the_tick() {
    let ways: [fn(&mut App); 4] = [
        |app| {
            send_focus(app, false);
            app.update();
        },
        |app| press_key(app, Key::Escape),
        hold_ctrl_c,
        |app| {
            press_key(app, Key::Escape);
            press_key(app, Key::ArrowUp);
            press_key(app, Key::Enter);
        },
    ];
    for (index, way_out) in ways.into_iter().enumerate() {
        let drawer = Drawer::default();
        let mut app = play(&drawer);
        until_your_turn(&mut app);
        updates(&mut app, 30);
        way_out(&mut app);
        let left = view(&app);
        drop(app);
        let mut app = run(&drawer);
        press_key(&mut app, character(' '));
        // The update that ends the program may still play a tick.
        let ends = index >= 2;
        let missing = left.tick - view(&app).tick;
        assert!(missing <= u64::from(ends), "way {index}: {missing} ticks");
    }
}

#[test]
fn a_new_game_takes_the_place_of_the_one_that_waits_only_once_it_begins() {
    let drawer = Drawer::default();
    let mut app = play(&drawer);
    let first = view(&app).colony;
    leave(&mut app);
    title::mark(&mut app, Entry::Start);
    app.update();
    let frame = composed_frame(&app);
    assert!(frame.contains("A new game replaces the one"), "{frame}");
    press_key(&mut app, character(' '));
    press_key(&mut app, character(' '));
    press_key(&mut app, Key::Escape);
    press_key(&mut app, Key::Escape);
    assert_eq!(menu(&app), Menu::Title(Entry::Start));
    assert!(composed_frame(&app).contains("CONTINUE"), "it still waits");

    launch(&mut app);
    land(&mut app);
    let second = view(&app).colony;
    assert_ne!(first.plots, second.plots);
    leave(&mut app);
    for mut app in [app, run(&drawer)] {
        press_key(&mut app, character(' '));
        assert_eq!(view(&app).colony.plots, second.plots);
    }
}

#[test]
fn it_comes_back_with_the_settings_it_was_started_with() {
    let drawer = Drawer::default();
    let mut app = run(&drawer);
    *app.world_mut().resource_mut::<Settings>() = OTHERS;
    launch(&mut app);
    land(&mut app);
    let rules = game(&app).rules().clone();
    leave(&mut app);
    let line = "Desert, before round 1.";
    *app.world_mut().resource_mut::<Settings>() = Settings::default();
    for mut app in [app, run(&drawer)] {
        assert!(composed_frame(&app).contains(line));
        press_key(&mut app, character(' '));
        let play = game(&app);
        assert_eq!(play.rules(), &rules);
        assert_eq!(play.view().colony.world, WorldId::Desert);
        app.world_mut().resource_mut::<Play>().start_over();
        let play = game(&app);
        assert_eq!(play.rules(), &rules, "another is played by them too");
    }
}

#[test]
fn nothing_waits_once_the_last_round_is_over() {
    let drawer = Drawer::default();
    let rules = Rules {
        rounds: 1,
        ..Rules::standard()
    };
    let mut app = play_with(rules.clone(), &drawer);
    assert!(drawer.read(Item::Game).is_some());
    ending::play_out(&mut app);
    assert_eq!(drawer.read(Item::Game), None);
    hold_ctrl_c(&mut app);
    assert_eq!(drawer.read(Item::Game), None, "nor when the program ends");
    ending::leave_standings(&mut app);
    assert_eq!(menu(&app), Menu::Title(Entry::Start));
    let app = run_with(rules, &drawer, SMALLEST);
    assert_eq!(menu(&app), Menu::Title(Entry::Start));
    assert!(!composed_frame(&app).contains("The game that waited"));
}

#[test]
fn a_game_goes_on_with_the_rivals_it_was_kept_with() {
    let mut drawer = Drawer::default();
    drop(play(&drawer));
    let mut kept = Kept::opened(&drawer.read(Item::Game).unwrap()).unwrap();
    kept.players[1..].fill(Player::Bot(Temper::Agitator));
    kept.mark = kept.again(&Rules::standard()).mark();
    drawer.write(Item::Game, &kept.packed());
    let mut app = run(&drawer);
    assert_eq!(menu(&app), Menu::Title(Entry::Continue));
    press_key(&mut app, character(' '));
    press_key(&mut app, Key::Escape);
    updates(&mut app, 200);
    leave(&mut app);
    let again = Kept::opened(&drawer.read(Item::Game).unwrap()).unwrap();
    assert!(again.log.ticks() > kept.log.ticks());
    assert_eq!(again.players, kept.players);
    assert!(!is_lost(&run(&drawer)));
}

/// Whether a run says that the game that was kept is gone, and offers none.
fn is_lost(app: &App) -> bool {
    let frame = composed_frame(app);
    let says_so = frame.contains("The game that waited is from another version, or damaged.");
    says_so && !frame.contains("CONTINUE") && menu(app) == Menu::Title(Entry::Start)
}

#[test]
fn a_game_by_other_rules_is_let_go_but_not_thrown_away() {
    let drawer = Drawer::default();
    drop(play(&drawer));
    let kept = drawer.read(Item::Game);
    let other = Rules {
        rounds: 1,
        ..Rules::standard()
    };
    let mut app = run_with(other, &drawer, SMALLEST);
    assert!(is_lost(&app));
    assert_eq!(
        drawer.read(Item::Game),
        kept,
        "the old version still has it"
    );
    launch(&mut app);
    land(&mut app);
    ending::play_out(&mut app);
    ending::leave_standings(&mut app);
    updates(&mut app, 50);
    let frame = composed_frame(&app);
    assert!(frame.contains("> START <"), "{frame}");
    assert!(!frame.contains("The game that waited"), "{frame}");
}

#[test]
fn a_damaged_game_is_let_go() {
    let mut drawer = Drawer::default();
    drop(play(&drawer));
    let kept = drawer.read(Item::Game).unwrap();
    assert!(!is_lost(&run(&drawer)));
    let mut damaged: Vec<Vec<u8>> = [0, 1, 7, 8, 9, kept.len() / 2, kept.len() - 1]
        .map(|length| kept[..length].to_vec())
        .into();
    for at in [0, 1, kept.len() / 2, kept.len() - 1] {
        let mut bytes = kept.clone();
        bytes[at] ^= 1;
        damaged.push(bytes);
    }
    for bytes in damaged {
        drawer.write(Item::Game, &bytes);
        assert!(is_lost(&run(&drawer)), "{} bytes", bytes.len());
    }
}

#[test]
fn a_shelf_that_is_stuck_is_told_while_the_game_is_held() {
    let line = "This game can't be kept here.";
    let mut drawer = Drawer {
        refused: Some(Item::Game),
        ..Drawer::default()
    };
    let mut app = play(&drawer);
    press_key(&mut app, Key::Escape);
    assert!(composed_frame(&app).contains(line));
    // It still waits for as long as the program runs, and is still not kept.
    press_key(&mut app, Key::Escape);
    leave(&mut app);
    assert_eq!(menu(&app), Menu::Title(Entry::Continue));
    press_key(&mut app, character('m'));
    assert!(drawer.read(Item::Settings).is_some());
    press_key(&mut app, character(' '));
    app.update();
    assert!(composed_frame(&app).contains(line));
    drawer.refused = Some(Item::Settings);
    let mut app = play(&drawer);
    leave(&mut app);
    press_key(&mut app, character('m'));
    press_key(&mut app, character(' '));
    app.update();
    assert_eq!(open(&app), Open::Pause(0));
    assert!(!composed_frame(&app).contains(line), "the game is kept");
}

#[test]
fn five_rows_fit_under_the_parade_in_every_window() {
    let drawer = Drawer::default();
    drop(play(&drawer));
    title::has_rows(&run(&drawer), &entries(true, false));

    let app = run_with(Rules::standard(), &drawer, LARGE);
    let (bright, dim) = (Art::standard().menu.prompt, Art::standard().menu.dim);
    let inks = [Color::from(bright), Color::from(dim)];
    let world = world_view(&app);
    let is_lettered = |y: &u16| (0..world.width).any(|x| inks.contains(&pixel(&app, x, *y)));
    let from = 2 * (crate::game::title::under_parade(&screen(&app)) - world.y);
    let lettered: Vec<_> = (from..2 * world.height).filter(is_lettered).collect();
    assert_eq!(lettered.len(), 5 * letters::HEIGHT, "none is cut");
}

/// The settings, the bots' speed, and the sound.
fn chosen(app: &App) -> (Settings, u32, Sound) {
    let world = app.world();
    let speed = world.resource::<Play>().speed;
    (*world.resource::<Settings>(), speed, sound(app))
}

#[test]
fn settings_last_wherever_they_are_changed() {
    let drawer = Drawer::default();
    let mut app = run(&drawer);
    let first = (Settings::default(), 1, Sound::On);
    assert_eq!(chosen(&app), first, "nobody has chosen yet");
    title::mark(&mut app, Entry::Settings);
    press_key(&mut app, Key::Enter);
    for _ in 0..5 {
        press_key(&mut app, Key::ArrowRight);
        press_key(&mut app, Key::ArrowDown);
    }
    assert_eq!(chosen(&app), (OTHERS, 2, Sound::NoMusic));
    let mut app = run(&drawer);
    assert_eq!(chosen(&app), (OTHERS, 2, Sound::NoMusic));

    // `m` and `f` in a game.
    launch(&mut app);
    land(&mut app);
    press_key(&mut app, character('m'));
    leave_table(&mut app);
    run_until(&mut app, |phase| matches!(phase, Phase::Turn(_)));
    while !game(&app).is_bots_turn() {
        app.update();
    }
    press_key(&mut app, character('f'));
    assert_eq!(chosen(&app), (OTHERS, 4, Sound::Off));
    assert_eq!(chosen(&run(&drawer)), (OTHERS, 4, Sound::Off));
}

#[test]
fn settings_that_make_no_sense_are_as_at_first_and_missing_ones_too() {
    let first = (Settings::default(), 1, Sound::On);
    let mut drawer = Drawer::default();
    for text in [
        "",
        "no",
        "(bot_speed:3)",
        "(settings:(world:Moon))",
        "(sound:Loud)",
        "\u{0}",
    ] {
        drawer.write(Item::Settings, text.as_bytes());
        assert_eq!(chosen(&run(&drawer)), first, "{text}");
    }
    let settings = Settings {
        mode: Mode::Quick,
        ..Settings::default()
    };
    let newer = "(settings:(length:Quick),bot_speed:0,sound:NoMusic,portraits:7)";
    let older = "(settings:(length:Quick),bot_speed:2,is_muted:true)";
    for (text, speed, sound) in [(newer, 1, Sound::NoMusic), (older, 2, Sound::On)] {
        drawer.write(Item::Settings, text.as_bytes());
        assert_eq!(chosen(&run(&drawer)), (settings, speed, sound), "{text}");
    }
}

#[test]
fn a_scene_goes_on_with_what_the_colony_had_before_it() {
    let drawer = Drawer::default();
    let mut rules = Rules::standard();
    rules.turn.ticks = 40;
    let mut app = play_with(rules.clone(), &drawer);
    leave_table(&mut app);
    run_until(&mut app, |phase| matches!(phase, Phase::Happening { .. }));
    let before = game(&app).stock();
    press_key(&mut app, Key::Escape);
    drop(app);
    let mut app = run_with(rules, &drawer, SMALLEST);
    press_key(&mut app, character(' '));
    assert!(matches!(view(&app).phase, Phase::Happening { .. }));
    assert_eq!(game(&app).stock(), before);
}
