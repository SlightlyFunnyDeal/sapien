//! The parts of the server, most of them without a network. `tests/server` has the rest.

mod bans;
mod door;
mod limits;
mod line;
mod queue;
mod visits;

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use sapien::host::{
    ClientMsg, Code, Denial, Greeting, Hello, Kept, Name, Room, ServerMsg, Who, pack,
};
use sapien::sim::{Cat, Difficulty, Input, Mode, Opening, Race, Rules, Suit, WorldId};
use tokio::io::{AsyncReadExt, AsyncWriteExt, duplex, split};
use tokio::sync::mpsc::channel;
use tokio::time::Instant;

use super::args::{Order, order};
use super::caller::{Pace, play};
use super::keeper::{Keeper, replay};
use super::lobby::{GAMES, GUESSES, LINES, Lobby, MADE, OUTBOX, Way};
use super::network::Network;
use super::table::{Comer, Knock, Line};

const CAT: Cat = Cat {
    race: Race::Stray,
    suit: Suit::Blue,
};
const OPENING: Opening = Opening {
    world: WorldId::PenalColony,
    difficulty: Difficulty::Standard,
    mode: Mode::Quick,
};
const NEW: Hello = Hello {
    code: None,
    is_open: false,
    name: Name::NONE,
    cat: CAT,
    opening: OPENING,
    is_quick: false,
};

/// A folder that only this test uses, and that goes with it.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let name = format!("sapiend-{}-{name}", std::process::id());
        Self(std::env::temp_dir().join(name))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn asked(args: &[&str]) -> Result<Order, String> {
    let args: Vec<_> = args.iter().map(ToString::to_string).collect();
    order(&args)
}

#[test]
fn the_command_line_says_what_to_do() {
    let listen: SocketAddr = "[::]:2222".parse().unwrap();
    let folder = PathBuf::from("here");
    let serve = |listen| {
        Ok(Order::Serve {
            folder: folder.clone(),
            listen,
        })
    };
    assert_eq!(asked(&["--data", "here"]), serve(listen));
    let local = "127.0.0.1:1".parse().unwrap();
    let args = ["--listen", "127.0.0.1:1", "--data", "here"];
    assert_eq!(asked(&args), serve(local));
    assert_eq!(asked(&["replay", "a"]), Ok(Order::Replay("a".into())));
    assert_eq!(asked(&["--data", "a", "--help"]), Ok(Order::Help));
    assert_eq!(asked(&["-V"]), Ok(Order::Version));
    for (args, why) in [
        (&[][..], "--data has to say"),
        (&["--data"], "--data of what"),
        (&["replay"], "replay of what"),
        (&["replay", "a", "b"], "argument: b"),
        (&["--data", "a", "replay", "b"], "argument: replay"),
        (&["--data", "a", "--listen", "2222"], "not an address"),
        (&["serve"], "argument: serve"),
    ] {
        let refused = asked(args).unwrap_err();
        assert!(refused.contains(why), "{args:?}: {refused}");
    }
}

#[test]
fn whoever_says_too_much_is_cut_off_but_not_after_a_stall() {
    let start = Instant::now();
    let mut pace = Pace::new(start);
    // As a game does: a word every 40 ms, and all of 4 seconds at once.
    for at in 0..1000 {
        assert!(pace.allows(start + Duration::from_millis(40) * at));
    }
    let after = start + Duration::from_secs(44);
    assert!((0..100).all(|_| pace.allows(after)));
    let count = (0..1000).take_while(|_| pace.allows(after)).count();
    assert_eq!(count, 100);
}

fn lobby(folder: &Folder) -> Arc<Lobby> {
    Arc::new(Lobby::new(Keeper::new(&folder.0).unwrap()))
}

/// One of many networks, each a house.
fn house(at: usize) -> Network {
    Network::of([192, 0, 2, at as u8].into())
}

/// Somebody on a line, who has the same number as it.
fn comer(who: u8) -> Comer {
    Comer {
        who: Who([who; 32]),
        from: house(who.into()),
        line: who.into(),
    }
}

#[tokio::test]
async fn wrong_codes_are_counted_by_the_network_they_come_from() {
    let folder = Folder::new("codes");
    let lobby = lobby(&folder);
    let guess = Hello {
        code: Some(Code::nth(0)),
        ..NEW
    };
    let from = |text: &str| lobby.find(&guess, Network::read(text).unwrap()).err();
    for _ in 0..GUESSES {
        assert_eq!(from("2001:db8:1:2::3"), Some(Denial::NoSuchGame));
        assert_eq!(from("192.0.2.7"), Some(Denial::NoSuchGame));
    }
    for same in ["2001:db8:1:2:ffff::9", "192.0.2.7", "::ffff:192.0.2.7"] {
        assert_eq!(from(same), Some(Denial::Busy), "{same}");
    }
    for other in ["2001:db8:1:3::3", "192.0.2.8"] {
        assert_eq!(from(other), Some(Denial::NoSuchGame), "{other}");
    }
    // They may still have a game of their own.
    assert!(lobby.find(&NEW, house(7)).is_ok());
}

#[tokio::test]
async fn there_are_only_so_many_games_and_none_while_it_closes() {
    let folder = Folder::new("games");
    let lobby = lobby(&folder);
    let games: Vec<_> = (0..GAMES)
        .map(|at| lobby.find(&NEW, house(at / MADE)))
        .collect();
    assert!(games.iter().all(Result::is_ok));
    assert_eq!(lobby.find(&NEW, house(99)).err(), Some(Denial::Busy));
    assert_eq!(lobby.close(), GAMES);
    assert_eq!(lobby.find(&NEW, house(99)).err(), Some(Denial::Closing));
    // None has begun, so all of them go.
    let all_go = async {
        while !lobby.is_empty() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    let waited = tokio::time::timeout(Duration::from_secs(5), all_go).await;
    waited.expect("a game that is over gives its code back");
}

/// Has somebody come from this house, for a game with this code or a new one.
async fn come(lobby: &Arc<Lobby>, code: Option<Code>, who: u8, at: usize) -> Way {
    let from = house(at);
    let comer = Comer { from, ..comer(who) };
    lobby.enter(Hello { code, ..NEW }, comer).await.unwrap()
}

/// The code of the room they wait in.
async fn room_of(way: &mut Way) -> Option<Code> {
    match way.from.recv().await {
        Some(ServerMsg::Waiting(waiting)) => Some(waiting.code),
        other => panic!("they did not get in: {other:?}"),
    }
}

#[tokio::test(start_paused = true)]
async fn a_line_that_says_nothing_for_five_seconds_is_closed() {
    let folder = Folder::new("silent");
    let mut way = come(&lobby(&folder), None, 1, 0).await;
    let start = Knock::Said(1, ClientMsg::Start);
    way.to.send(start).await.unwrap();
    let start = Instant::now();
    while way.from.recv().await.is_some() {}
    let took = start.elapsed().as_secs_f32();
    // The first of the 100 ticks may be there already.
    assert!((4.9..5.5).contains(&took), "{took}");
}

#[tokio::test(start_paused = true)]
async fn a_game_that_is_given_up_frees_its_place_and_its_code() {
    let folder = Folder::new("free");
    let lobby = lobby(&folder);
    let mut way = come(&lobby, None, 1, 0).await;
    let code = room_of(&mut way).await;
    drop(way);
    for at in 1..GAMES {
        lobby.find(&NEW, house(at)).unwrap();
    }
    let again = Hello { code, ..NEW };
    assert!(lobby.find(&again, house(0)).is_ok());
    assert_eq!(lobby.find(&NEW, house(0)).err(), Some(Denial::Busy));
    // Before its first game that takes a minute.
    tokio::time::sleep(Duration::from_secs(62)).await;
    assert_eq!(lobby.find(&again, house(0)).err(), Some(Denial::NoSuchGame));
    assert!(lobby.find(&NEW, house(0)).is_ok());
}

#[test]
fn a_key_has_only_so_many_lines_at_once() {
    let folder = Folder::new("lines");
    let lobby = lobby(&folder);
    let who = Who([1; 32]);
    // Wherever they come from.
    let admit = |who, at| lobby.admit(lobby.comer(who, house(at)));
    let mut places: Vec<_> = (0..LINES).map(|at| admit(who, at).unwrap()).collect();
    assert_eq!(admit(who, 9).err(), Some(Denial::Busy));
    assert!(admit(Who([2; 32]), 0).is_ok());
    places.pop();
    assert!(admit(who, 9).is_ok());
}

/// A short game that somebody only watched, and pressed Space in.
fn finished() -> Kept {
    let mut room = Room::new(Code::nth(3), OPENING, Rules::standard(), 99);
    let who = Who([1; 32]);
    room.enter(who, Name::NONE, CAT).unwrap();
    room.hear(who, &ClientMsg::Start);
    for tick in 0..40_000 {
        if tick % 20 == 0 {
            room.hear(who, &ClientMsg::Input(Input::Act, tick));
        }
        room.tick();
        if let Some(game) = room.again(1) {
            return game;
        }
    }
    panic!("it never ended");
}

#[test]
fn a_kept_game_is_played_again_to_the_same_end() {
    let folder = Folder::new("kept");
    let keeper = Keeper::new(&folder.0).unwrap();
    let mut game = finished();
    keeper.keep(Code::nth(3), &game).unwrap();
    let kept: Vec<_> = std::fs::read_dir(folder.0.join("games")).unwrap().collect();
    let path = kept[0].as_ref().unwrap().path();
    assert_eq!(kept.len(), 1);
    let name = path.file_name().unwrap().to_str().unwrap();
    let (code, version) = (Code::nth(3), Greeting::VERSION);
    assert!(name.ends_with(&format!("-{code}-{version}.game")), "{name}");
    let text = replay(&path).unwrap();
    assert!(text.starts_with("Penal colony, 5 rounds"), "{text}");
    assert!(text.contains("Blue, a person"), "{text}");
    assert_eq!(text.matches("a bot").count(), 3, "{text}");
    assert!(text.contains("the humans"), "{text}");
    assert!(text.ends_with("It came to the same game."), "{text}");

    game.mark += 1;
    let mut bytes = game.packed();
    std::fs::write(&path, &bytes).unwrap();
    assert!(replay(&path).unwrap().contains("ANOTHER"));
    bytes[9] ^= 1;
    std::fs::write(&path, bytes).unwrap();
    assert!(replay(&path).unwrap_err().to_string().contains("damaged"));
}

#[test]
fn it_has_the_same_key_every_time_and_nobody_else_can_read_it() {
    use std::os::unix::fs::PermissionsExt;

    let folder = Folder::new("key");
    let key = || Keeper::new(&folder.0).unwrap().key().unwrap();
    let first = key();
    assert_eq!(first.public_key(), key().public_key());
    let mode = std::fs::metadata(folder.0.join("key"))
        .unwrap()
        .permissions();
    assert_eq!(mode.mode() & 0o777, 0o600);
}
