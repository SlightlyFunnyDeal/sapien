//! A game with strangers from outside, and what the log says of all who came.

use super::*;

#[test]
fn strangers_meet_play_and_let_a_late_one_in_and_nobody_by_the_code() {
    let server = Server::new("strangers");
    let ask = |who: &str| {
        let hello = Hello {
            is_open: true,
            name: who.parse().unwrap(),
            ..NEW
        };
        server.call(who, hello)
    };
    let mut ann = ask("ann");
    let mut bob = ask("bob");
    let waiting = bob.waiting();
    assert_eq!((waiting.people.len(), waiting.you), (2, 1));
    assert!(waiting.clock.is_some_and(|clock| clock > 30));
    let is_named = |name: &Name| *name != Name::NONE;
    assert!(!waiting.people.iter().any(|it| is_named(&it.name)));
    let ready = ClientMsg::Choose {
        what: Choice::Ready,
        is_back: false,
    };
    ann.say(&ready);
    bob.say(&ready);
    let begin = ann.begin();
    assert!(begin.is_open && begin.code == waiting.code);
    server.logs("person, person, bot, bot");
    let cat = ask("cat");
    let begin = cat.begin();
    assert_eq!(begin.code, waiting.code);
    assert!(!begin.now.names.iter().any(is_named));
    assert_eq!(
        begin.now.update.view.people,
        [true, false, true, true],
        "as seen from the third seat"
    );
    let code = Some(waiting.code);
    let eve = server.call("eve", Hello { code, ..NEW });
    assert_eq!(eve.denial(), Denial::NoSuchGame);
}

#[test]
fn the_log_has_no_key_no_address_and_no_name() {
    let mut server = Server::new("log");
    let name = "ANN".parse().unwrap();
    let mut ann = server.call("ann", Hello { name, ..NEW });
    ann.waiting();
    ann.say(&ClientMsg::Start);
    ann.begin();
    let code = Some(Code::nth(0));
    server.call("bob", Hello { code, ..NEW }).denial();
    let bans = format!("who is this\n{}\n203.0.113.7\n", server.fingerprint("ann"));
    fs::write(server.folder.join("data/bans"), bans).unwrap();
    assert_eq!(ann.denial(), Denial::Banned);
    server.signal("INT");
    finish(&mut server.child);
    let log = server.log();
    assert!(log.contains("person, bot, bot, bot"), "{log}");
    assert!(log.contains("bans, line 1: "), "{log}");
    for secret in ["SHA256", "127.0.0.1", "203.0", "ssh-", "ANN", "who is this"] {
        assert!(!log.contains(secret), "{secret}: {log}");
    }
    for who in ["ann", "bob"] {
        let key = fs::read_to_string(server.folder.join(format!("{who}.pub"))).unwrap();
        let key = key.split(' ').nth(1).unwrap();
        assert!(!log.contains(key), "{log}");
    }
}
