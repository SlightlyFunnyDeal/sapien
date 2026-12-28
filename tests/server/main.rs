//! The server from outside: the machine's own `ssh` against a `sapiend` of the test's own.

#![cfg(unix)]

mod limits;
mod strangers;
mod there;

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::RecvTimeoutError::Disconnected;
use std::thread;
use std::time::{Duration, Instant};

use sapien::bots::Temper;
use sapien::host::{
    Choice, ClientMsg, Code, Denial, Greeting, Hello, Host, Kept, Name, Player, Waiting,
};
use sapien::sim::{
    Cat, Difficulty, Input, Mode, Opening, Phase, Race, Rules, SEATS, Suit, View, World, WorldId,
};
use there::{SOON, Server, finish, run};

const NEW: Hello = Hello {
    code: None,
    is_open: false,
    name: Name::NONE,
    cat: Cat {
        race: Race::Void,
        suit: Suit::Red,
    },
    opening: Opening {
        world: WorldId::Desert,
        difficulty: Difficulty::Standard,
        mode: Mode::Quick,
    },
    is_quick: false,
};

#[test]
fn four_people_play_and_one_comes_back() {
    let server = Server::new("play");
    let mut ann = server.call("ann", NEW);
    let waiting = ann.waiting();
    assert_eq!((waiting.people.len(), waiting.you), (1, 0));
    let code = Some(waiting.code);
    let there = Hello { code, ..NEW };
    let bob = server.call("bob", there);
    let waiting = bob.waiting();
    assert_eq!((waiting.people.len(), waiting.you), (2, 1));
    assert_ne!(waiting.people[0].cat.suit, waiting.people[1].cat.suit);
    let mut others = ["cat", "dan"].map(|who| {
        let line = server.call(who, there);
        line.waiting();
        line
    });
    ann.say(&ClientMsg::Start);
    let mut suits = Vec::new();
    for line in [&ann, &bob].into_iter().chain(&others) {
        let begin = line.begin();
        assert_eq!((begin.code, begin.opening), (waiting.code, NEW.opening));
        assert_eq!(begin.now.update.view.people, [true; 4]);
        suits.push(begin.now.update.view.colony.cats[0].suit);
    }
    assert_eq!(suits, [Suit::Red, Suit::Blue, Suit::Green, Suit::Purple]);
    server.logs("person, person, person, person");

    // Bob's line is cut, and a bot plays until there is another one.
    drop(bob);
    ann.say(&ClientMsg::At(1));
    let is_gone = |view: &View| view.people == [true, false, true, true];
    let by = Instant::now() + Duration::from_secs(8);
    let mut at = 0;
    let gone = loop {
        // Whoever says nothing is gone too.
        for line in others.iter_mut().chain([&mut ann]) {
            line.say(&ClientMsg::At(at));
        }
        let view = ann.until(|_| true);
        at = view.tick;
        if is_gone(&view) {
            break view;
        }
        assert!(Instant::now() < by, "nobody took the seat");
    };
    assert!(gone.tick > 90, "after 5 seconds: {}", gone.tick);
    server.logs("person, bot, person, person");
    let bob = server.call("bob", there);
    let begin = bob.begin();
    assert!(begin.now.update.view.people[0]);
    assert_eq!(begin.now.update.view.colony.cats[0].suit, Suit::Blue);
    let tick = begin.now.update.view.tick;
    bob.until(|view| view.tick > tick + 5);
}

#[test]
fn what_people_go_by_and_choose_is_what_everybody_gets() {
    let server = Server::new("choose");
    let name: Name = "ANN".parse().unwrap();
    let mut ann = server.call("ann", Hello { name, ..NEW });
    let waiting = ann.waiting();
    assert_eq!(waiting.people[0].name, name);
    assert_eq!(waiting.opening, NEW.opening);
    let code = Some(waiting.code);
    let bob = server.call("bob", Hello { code, ..NEW });
    let back = |what| ClientMsg::Choose {
        what,
        is_back: true,
    };
    ann.say(&back(Choice::World));
    ann.say(&back(Choice::Race));
    let world = WorldId::Temperate;
    let is_so = |waiting: &Waiting| {
        waiting.opening.world == world && waiting.people[0].cat.race == Race::MaineCoon
    };
    while !is_so(&bob.waiting()) {}
    ann.say(&ClientMsg::Start);
    let begin = bob.begin();
    assert_eq!(
        (begin.opening.world, begin.now.update.view.colony.world),
        (world, world)
    );
    assert_eq!(begin.now.names[3], name, "counted from who looks");
}

#[test]
fn whoever_leaves_before_it_begins_is_gone_from_the_count_and_a_fifth_has_no_place() {
    let server = Server::new("count");
    let ann = server.call("ann", NEW);
    let code = Some(ann.waiting().code);
    let there = Hello { code, ..NEW };
    let others = ["bob", "cat", "dan"].map(|who| {
        let line = server.call(who, there);
        line.waiting();
        line
    });
    assert_eq!(server.call("eve", there).denial(), Denial::Full);
    while ann.waiting().people.len() != 4 {}
    drop(others);
    while ann.waiting().people.len() != 1 {}
}

#[test]
fn a_kept_game_is_played_again_from_the_command_line() {
    let opening = NEW.opening;
    let players = [Player::Bot(Temper::Steward); SEATS];
    let rules = opening.rules(&Rules::standard());
    let mut host = Host::new(rules, &World::of(opening.world), players, 7);
    while !matches!(host.phase(), Phase::Over) {
        host.step();
    }
    let (log, mark) = (host.log().clone(), host.mark());
    let game = Kept {
        opening,
        players,
        log,
        mark,
    };
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("replay.game");
    fs::write(&path, game.packed()).unwrap();
    let replay = |path: &Path| {
        let mut sapiend = Command::new(env!("CARGO_BIN_EXE_sapiend"));
        sapiend.arg("replay").arg(path).output().unwrap()
    };
    let output = replay(&path);
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{output:?}");
    assert!(text.ends_with("It came to the same game.\n"), "{text}");
    assert_eq!(replay(&path.join("nowhere")).status.code(), Some(1));
}

#[test]
fn of_two_lines_with_one_key_the_newer_one_has_the_seat() {
    let server = Server::new("newer");
    let mut old = server.call("bob", NEW);
    let code = Some(old.waiting().code);
    old.say(&ClientMsg::Start);
    old.begin();
    let new = server.call("bob", Hello { code, ..NEW });
    assert!(new.begin().now.update.view.people[0]);
    assert_eq!(old.denial(), Denial::Elsewhere);
    old.closes();
    let tick = new.until(|_| true).tick;
    new.until(|view| view.tick > tick + 5);
}

/// Asks for a game as `who`, and hears that they are nobody.
fn is_nobody(server: &Server, who: &str, options: &[&str]) {
    let output = run(server.ssh(who, options).arg("sapien"));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(255));
    assert!(stderr.contains("Permission denied (publickey)"), "{stderr}");
}

#[test]
fn nobody_gets_in_without_a_key_or_with_an_rsa_one() {
    let server = Server::new("keyless");
    let password = "PreferredAuthentications=password,keyboard-interactive,none";
    is_nobody(&server, "ann", &["-o", password, "-s"]);
    let mut keygen = Command::new("ssh-keygen");
    keygen.args(["-qt", "rsa", "-N", "", "-f"]);
    let made = run(keygen.arg(server.folder.join("rsa")));
    assert!(made.status.success(), "{made:?}");
    is_nobody(&server, "rsa", &["-s"]);
}

#[test]
fn nobody_gets_anything_but_the_game() {
    let server = Server::new("refusals");
    let is_refused = |options: &[&str], what: &[&str], why: &str| {
        let start = Instant::now();
        let output = run(server.ssh("ann", options).args(what));
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(255), "{why}: {stderr}");
        assert!(output.stdout.is_empty(), "{why}: {output:?}");
        assert!(stderr.contains(why), "{why}: {stderr}");
        // Less than an unanswered request would take, which the server gives up on.
        assert!(start.elapsed() < Duration::from_secs(9), "{why}: it waited");
    };
    is_refused(&["-T"], &[], "shell request failed");
    is_refused(&["-tt"], &[], "PTY allocation request failed");
    is_refused(&[], &["id"], "exec request failed");
    is_refused(&["-s"], &["sftp"], "subsystem request failed");
    is_refused(&["-s"], &["Sapien"], "subsystem request failed");
    // To another place by way of here, and from here to there.
    is_refused(&["-W", "127.0.0.1:22"], &[], "stdio forwarding failed");
    let back = ["-o", "ExitOnForwardFailure=yes", "-N", "-R"];
    let socket = server.folder.join("there").display().to_string();
    for from in ["0", &socket] {
        let way = format!("{from}:127.0.0.1:22");
        let options = [&back[..], &[&way]].concat();
        is_refused(&options, &[], "remote port forwarding failed");
    }
}

#[test]
fn what_comes_with_a_game_is_refused_and_the_game_is_not() {
    let server = Server::new("extras");
    let extras = ["-A", "-Y", "-o", "SetEnv=LC_ALL=evil", "-vv", "-s"];
    let mut ssh = server.ssh("ann", &extras);
    let output = run(ssh.arg("sapien").env("DISPLAY", ":0"));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("X11 forwarding request failed"), "{stderr}");
    assert!(stderr.contains("subsystem request accepted"), "{stderr}");
    assert!(output.stdout.len() > 4, "it still greets them");
}

#[test]
fn a_local_way_through_the_server_leads_nowhere() {
    let server = Server::new("forward");
    // A real place to reach, which must not be reached.
    let there = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    there.set_nonblocking(true).unwrap();
    let port = there.local_addr().unwrap().port();
    let near = server.folder.join("near");
    let way = format!("{}:127.0.0.1:{port}", near.display());
    let mut ssh = server.ssh("ann", &["-N", "-L", &way]).spawn().unwrap();
    let by = Instant::now() + Duration::from_secs(9);
    let mut stream = loop {
        match std::os::unix::net::UnixStream::connect(&near) {
            Ok(stream) => break stream,
            Err(_) if Instant::now() < by => thread::sleep(Duration::from_millis(20)),
            Err(error) => panic!("{error}"),
        }
    };
    stream.set_read_timeout(Some(SOON)).unwrap();
    assert_eq!(stream.read(&mut [0]).unwrap(), 0, "it is closed at once");
    assert!(there.accept().is_err());
    let _ = ssh.kill();
    let _ = ssh.wait();
}

#[test]
fn another_version_hears_which_one_this_is() {
    let server = Server::new("version");
    let mut line = server.line("ann");
    line.say(&Greeting {
        version: "9.9.9".into(),
        game: 1,
    });
    assert_eq!(line.greeting.recv_timeout(SOON), Ok(Greeting::new()));
    // It is not asked which game it wants, whatever it says.
    line.say(&ClientMsg::Hello(NEW));
    assert_eq!(line.heard.recv_timeout(SOON).err(), Some(Disconnected));
    assert!(line.closes() < Duration::from_secs(3));

    // One that plays the same is asked.
    let mut line = server.line("bob");
    line.say(&Greeting {
        version: "9.9.9".into(),
        ..Greeting::new()
    });
    line.say(&ClientMsg::Hello(NEW));
    line.waiting();
}

#[test]
fn before_an_update_games_go_on_and_no_new_ones_begin() {
    let mut server = Server::new("update");
    let mut ann = server.call("ann", NEW);
    let code = ann.waiting().code;
    ann.say(&ClientMsg::Start);
    ann.begin();
    let bob = server.call("bob", NEW);
    bob.waiting();
    server.signal("TERM");
    server.logs("no new games, and 2 to finish");
    assert_eq!(bob.denial(), Denial::Closing);
    assert_eq!(server.call("cat", NEW).denial(), Denial::Closing);
    drop(ann);
    let mut ann = server.call(
        "ann",
        Hello {
            code: Some(code),
            ..NEW
        },
    );
    let begin = ann.begin();
    ann.say(&ClientMsg::Input(Input::Act, begin.now.update.view.tick));
    ann.until(|view| view.tick > begin.now.update.view.tick + 20);
    assert!(server.child.try_wait().unwrap().is_none());

    server.signal("TERM");
    finish(&mut server.child);
    assert!(server.child.wait().unwrap().success());
    ann.closes();
    // Nothing is kept of a game that was not finished.
    let games = fs::read_dir(server.folder.join("data/games")).unwrap();
    assert_eq!(games.count(), 0);
}

#[test]
fn an_interrupt_ends_it_at_once_and_it_knows_its_key_again_and_not_who_came_long_ago() {
    let mut server = Server::new("interrupt");
    let line = server.call("ann", NEW);
    line.waiting();
    let key = fs::read(server.folder.join("data/key")).unwrap();
    server.signal("INT");
    finish(&mut server.child);
    line.closes();
    let old = server.folder.join("data/visits/2020-02-29");
    fs::write(&old, "").unwrap();
    let again = Server::start(server.folder.clone());
    assert_eq!(fs::read(again.folder.join("data/key")).unwrap(), key);
    let by = Instant::now() + SOON;
    while old.exists() {
        assert!(
            Instant::now() < by,
            "it is still written down who came then"
        );
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_bad_argument_exits_with_2_and_the_usage() {
    let mut sapiend = Command::new(env!("CARGO_BIN_EXE_sapiend"));
    let output = sapiend.arg("--port").output().unwrap();
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("Usage: sapiend --data"), "{stderr}");
    let mut sapiend = Command::new(env!("CARGO_BIN_EXE_sapiend"));
    let output = sapiend.arg("--version").output().unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(stdout, concat!("sapiend ", env!("CARGO_PKG_VERSION"), "\n"));
}
