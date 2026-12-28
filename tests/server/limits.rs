//! Who is turned away, and what is written down of them.

use super::*;

#[test]
fn a_strangers_code_leads_nowhere_and_is_not_asked_for_long() {
    let server = Server::new("codes");
    let ann = server.call("ann", NEW);
    let real = ann.waiting().code;
    let wrong = (0..Code::COUNT).map(Code::nth).filter(|code| *code != real);
    for (at, code) in wrong.take(11).enumerate() {
        let code = Some(code);
        let line = server.call("bob", Hello { code, ..NEW });
        let expected = if at < 10 {
            Denial::NoSuchGame
        } else {
            Denial::Busy
        };
        assert_eq!(line.denial(), expected, "{at}");
        assert!(line.closes() < Duration::from_secs(3));
    }
}

#[test]
fn a_line_that_makes_no_sense_or_says_too_much_is_closed() {
    let server = Server::new("nonsense");
    // Nothing at all, a shell's words, and a message of 2 kB.
    let idle = server.line("ann");
    let mut noise = server.line("bob");
    noise.say(&"id; uname -a; cat /etc/passwd");
    let mut long = server.call("cat", NEW);
    long.waiting();
    // It makes sense as far as anyone reads.
    long.say(&(ClientMsg::At(0), vec![0_u8; 2048]));
    let mut flood = server.call("dan", NEW);
    flood.waiting();
    for _ in 0..500 {
        flood.say(&ClientMsg::At(0));
    }
    for line in [noise, long, flood] {
        assert!(line.closes() < Duration::from_secs(5));
    }
    let took = idle.closes();
    assert!(took < Duration::from_secs(13), "{took:?}");
    // It goes on for everybody else.
    server.call("eve", NEW).waiting();
}

#[test]
fn a_key_has_three_lines_at_most() {
    let server = Server::new("lines");
    let lines: Vec<_> = (0..3).map(|_| server.call("ann", NEW)).collect();
    for line in &lines {
        line.waiting();
    }
    assert_eq!(server.call("ann", NEW).denial(), Denial::Busy);
    server.call("bob", NEW).waiting();
}

#[test]
fn who_came_is_written_down_by_key_and_network_and_not_by_name() {
    let server = Server::new("visits");
    let name: Name = "ANN".parse().unwrap();
    let mut ann = server.call("ann", Hello { name, ..NEW });
    let code = ann.waiting().code;
    let other = (0..9).map(Code::nth).find(|other| *other != code);
    let bob = server.call("bob", Hello { code: other, ..NEW });
    assert_eq!(bob.denial(), Denial::NoSuchGame);
    ann.say(&ClientMsg::Start);
    ann.begin();
    let by = Instant::now() + SOON;
    let list = loop {
        let files = fs::read_dir(server.folder.join("data/visits")).unwrap();
        let list = files.map(|file| fs::read_to_string(file.unwrap().path()).unwrap());
        let list = list.collect::<String>();
        if list.lines().count() == 3 {
            break list;
        }
        assert!(Instant::now() < by, "{list}");
        thread::sleep(Duration::from_millis(20));
    };
    let (ann, bob) = (server.fingerprint("ann"), server.fingerprint("bob"));
    let other = other.unwrap();
    for line in [
        format!("{code} waits        {ann} 127.0.0.1"),
        format!("{other} no-such-game {bob} 127.0.0.1"),
        format!("{code} red          {ann} 127.0.0.1"),
    ] {
        assert!(list.contains(&format!("{line}\n")), "{line}: {list}");
    }
    assert!(!list.contains("ANN"), "{list}");
}

#[test]
fn whoever_is_banned_hears_of_it_in_the_middle_of_a_game_and_when_they_come_again() {
    let server = Server::new("banned");
    let mut ann = server.call("ann", NEW);
    let code = Some(ann.waiting().code);
    let there = Hello { code, ..NEW };
    let bob = server.call("bob", there);
    bob.waiting();
    while ann.waiting().people.len() != 2 {}
    ann.say(&ClientMsg::Start);
    let tick = bob.begin().now.update.view.tick;
    bob.until(|view| view.tick > tick);

    // As whoever runs the server would have it from the key.
    let key = server.fingerprint("bob");
    let list = server.folder.join("data/bans");
    fs::write(
        &list,
        format!("# not again\n{key} they know why\nand their friend\n"),
    )
    .unwrap();
    server.logs("bans, line 3");
    server.logs("bans: 1");
    assert_eq!(bob.denial(), Denial::Banned);
    bob.closes();
    assert_eq!(server.call("bob", there).denial(), Denial::Banned);
    assert_eq!(server.call("bob", NEW).denial(), Denial::Banned);
    // The game goes on for everybody else.
    ann.say(&ClientMsg::At(0));
    let tick = ann.until(|_| true).tick;
    ann.until(|view| view.tick > tick + 5);

    server.call("cat", NEW).waiting();

    // All of them come from this machine.
    fs::write(&list, "127.0.0.0/8").unwrap();
    server.logs("bans: 1");
    assert_eq!(server.call("cat", NEW).denial(), Denial::Banned);
    ann.closes();
}
