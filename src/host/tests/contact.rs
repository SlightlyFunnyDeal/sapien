//! How a client finds its game on a server, and what tells two versions apart.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use super::*;
use crate::host::wire::{GAME, numbers};
use crate::sim::Opening;

/// A line whose other end is the test.
#[derive(Debug, Clone, Default)]
struct Scripted {
    news: Arc<Mutex<VecDeque<News>>>,
    said: Arc<Mutex<Vec<ClientMsg>>>,
}

impl Line for Scripted {
    fn send(&mut self, message: ClientMsg) {
        self.said.lock().unwrap().push(message);
    }

    fn poll(&mut self) -> Option<News> {
        self.news.lock().unwrap().pop_front()
    }
}

impl Scripted {
    /// Has this come, and returns what the client says to it.
    fn tell(&self, far: &mut Far, news: impl IntoIterator<Item = News>) -> Vec<ClientMsg> {
        self.news.lock().unwrap().extend(news);
        far.pass(TICK);
        std::mem::take(&mut self.said.lock().unwrap())
    }
}

const HELLO: Hello = Hello {
    code: None,
    is_open: false,
    name: Name::NONE,
    cat: Cat {
        race: Race::Void,
        suit: Suit::Green,
    },
    opening: Opening {
        world: WorldId::Desert,
        difficulty: crate::sim::Difficulty::Ruthless,
        mode: crate::sim::Mode::Quick,
    },
    is_quick: false,
};

fn called() -> (Far, Scripted) {
    let line = Scripted::default();
    (Far::join(Box::new(line.clone()), HELLO), line)
}

/// What a tick brings the only person in a game.
fn tick(host: &mut Host, guest: &Guest) -> Vec<News> {
    let updates = host.tick().into_iter();
    let ticks = updates.map(|(seat, update)| Box::new(guest.tell(seat, NAMES, update)));
    ticks
        .map(|tick| News::Said(ServerMsg::Tick(tick)))
        .collect()
}

fn begin(host: &Host, nth: u32) -> ServerMsg {
    let update = quiet(host.view(SeatId(0)), Vec::new());
    let now = Guest::default().tell(SeatId(0), NAMES, update);
    ServerMsg::Begin(Begin {
        code: Code::nth(7),
        opening: HELLO.opening,
        nth,
        is_open: false,
        now: Box::new(now),
    })
}

/// What the room of somebody alone in it says.
fn waiting(clock: Option<u8>) -> Waiting {
    Waiting {
        code: Code::nth(7),
        opening: HELLO.opening,
        is_quick: false,
        people: vec![Sitter {
            name: HELLO.name,
            cat: HELLO.cat,
            is_ready: false,
        }],
        you: 0,
        clock,
    }
}

#[test]
fn whoever_made_a_game_comes_back_to_it_and_does_not_make_another() {
    let (mut far, line) = called();
    assert_eq!((far.contact(), far.code()), (&Contact::Calling, None));
    let said = line.tell(&mut far, [News::Open]);
    assert_eq!(said, [ClientMsg::Hello(HELLO)]);

    let waiting = waiting(None);
    let told = News::Said(ServerMsg::Waiting(waiting.clone()));
    assert_eq!(line.tell(&mut far, [told]), []);
    assert_eq!((far.contact(), far.room()), (&Contact::On, Some(&waiting)));
    // Nor is anything shown of a room that can't be.
    for (people, you) in [(1, 1), (0, 0), (5, 0)] {
        let people = vec![waiting.people[0]; people];
        let code = Code::nth(8);
        let wrong = Waiting {
            code,
            people,
            you,
            ..waiting.clone()
        };
        line.tell(&mut far, [News::Said(ServerMsg::Waiting(wrong))]);
        assert_eq!(far.room(), Some(&waiting));
    }
    far.start();
    assert_eq!(line.tell(&mut far, []), [ClientMsg::Start]);

    let lost = News::Lost("no answer".into());
    line.tell(&mut far, [lost]);
    assert_eq!(far.contact(), &Contact::Lost("no answer".into()));
    assert_eq!(far.room(), Some(&waiting), "as it was last known");
    let again = Hello {
        code: Some(Code::nth(7)),
        ..HELLO
    };
    let said = line.tell(&mut far, [News::Open]);
    assert_eq!(said, [ClientMsg::Hello(again)]);
}

#[test]
fn a_game_is_found_as_it_stands_and_what_was_asked_before_is_forgotten() {
    let (mut far, line) = called();
    let mut host = host(against_each());
    let rules = Rules::standard();
    assert_eq!(far.take_opening(), None);
    line.tell(&mut far, [News::Open, News::Said(begin(&host, 0))]);
    assert!(far.has_begun() && far.is_done());
    assert_eq!(far.take_opening(), Some(HELLO.opening));
    assert!(!far.has_begun() && !far.is_done());
    assert_eq!((far.contact(), far.room()), (&Contact::On, None));
    let first = far.next(&rules);
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].view, host.view(SeatId(0)));
    // It is the same one when the line was cut, and another later on.
    line.tell(&mut far, [News::Open, News::Said(begin(&host, 0))]);
    assert_eq!(far.take_opening(), None);
    line.tell(&mut far, [News::Said(begin(&host, 1))]);
    assert_eq!(far.take_opening(), Some(HELLO.opening));
    assert_eq!(far.next(&rules).len(), 1);

    // Past the landing, the table and the lift-off, so a walk would show.
    for _ in 0..3 {
        host.handle(SeatId(0), Input::Act);
        host.step();
    }
    let guest = Guest::default();
    line.tell(&mut far, tick(&mut host, &guest));
    host.step();
    // As when the game stood still for as long as the line was cut.
    far.say(EAST, host.log().ticks());
    line.tell(
        &mut far,
        [News::Lost(String::new()), News::Said(begin(&host, 0))],
    );
    let shown = far.next(&rules);
    assert_eq!(shown.len(), 1, "what waited is older than this");
    assert_eq!(shown[0].view, host.view(SeatId(0)));
    assert_eq!(shown[0].view.walking, None);
    assert_eq!(far.contact(), &Contact::On);

    // The key of before is not foreseen either, now that keys are known to take a while.
    let mut late = Guest::default();
    late.hear(&ClientMsg::At(0), 3);
    line.tell(&mut far, tick(&mut host, &late));
    assert_eq!(far.next(&rules)[0].view.walking, None);
}

#[test]
fn a_client_that_shows_many_ticks_at_once_still_says_where_it_is() {
    let (mut far, line) = called();
    let mut host = host(against_each());
    line.tell(&mut far, [News::Said(begin(&host, 0))]);
    let rules = Rules::standard();
    let guest = Guest::default();
    let mut said = Vec::new();
    // Fourteen at a time, of which the last is hardly ever a multiple of ten.
    for _ in 0..20 {
        let told: Vec<_> = (0..14).flat_map(|_| tick(&mut host, &guest)).collect();
        line.tell(&mut far, told);
        far.next(&rules);
        said.extend(line.tell(&mut far, []));
    }
    let all: Vec<_> = (1..=20).map(|at| ClientMsg::At(at * 14)).collect();
    assert_eq!(said, all);
}

#[test]
fn a_code_is_four_letters_that_spell_nothing() {
    let codes: std::collections::BTreeSet<_> = (0..Code::COUNT)
        .map(|at| Code::nth(at).to_string())
        .collect();
    assert_eq!(codes.len(), 160_000, "each is another one");
    assert_eq!(Code::nth(Code::COUNT + 7), Code::nth(7), "round and round");
    let is_plain =
        |code: &String| code.len() == 4 && !code.contains(['A', 'E', 'I', 'O', 'U', 'Y']);
    assert!(codes.iter().all(is_plain));

    let code = Code::nth(1234);
    assert_eq!(code.to_string().parse(), Ok(code));
    assert_eq!(code.to_string().to_lowercase().parse(), Ok(code));
    for text in [
        "",
        "KMR",
        "KMRTT",
        "KMRA",
        "KM T",
        "KMR\n",
        "ÄKM",
        "\u{1b}[2J",
    ] {
        assert!(text.parse::<Code>().is_err(), "{text:?}");
        let frame = pack(&text).unwrap();
        assert!(unpack::<Code>(&frame[4..]).is_err(), "{text:?} over a line");
    }
    let frame = pack(&code).unwrap();
    assert_eq!(unpack::<Code>(&frame[4..]).unwrap(), code);
}

#[test]
fn a_name_is_eight_plain_letters_at_the_most_or_none() {
    for (text, name) in [("ann", "ANN"), ("R2-D2", "R2-D2"), ("EIGHTLET", "EIGHTLET")] {
        let read: Name = text.parse().unwrap();
        assert_eq!(read.to_string(), name);
        assert_ne!(read, Name::NONE);
        let frame = pack(&read).unwrap();
        assert_eq!(unpack::<Name>(&frame[4..]).unwrap(), read);
    }
    assert_eq!("".parse(), Ok(Name::NONE));
    assert_eq!(Name::default(), Name::NONE);
    for text in ["NINE-LETT", "A B", "ÄNN", "A\n", "\0", "\u{1b}[2J", "ann!"] {
        assert!(text.parse::<Name>().is_err(), "{text:?}");
        let frame = pack(&text).unwrap();
        assert!(unpack::<Name>(&frame[4..]).is_err(), "{text:?} over a line");
    }
}

#[test]
fn a_greeting_is_always_written_the_same_way() {
    let greeting = Greeting {
        version: "0.1.0".into(),
        game: 300,
    };
    // Never change this: another version could not say which one it is.
    assert_eq!(
        pack(&greeting).unwrap(),
        [8, 0, 0, 0, 5, b'0', b'.', b'1', b'.', b'0', 0xac, 2]
    );
    let mine = Greeting::new();
    let game = digest(digest(DIGEST, &GAME.to_le_bytes()), numbers().as_bytes());
    assert_eq!(mine.game, game, "a release is checked by `GAME` alone");
    assert_eq!(mine.version, env!("CARGO_PKG_VERSION"));
    let of_the_same_game = Greeting {
        game: 300,
        ..Greeting::new()
    };
    assert!(greeting.plays_with(&of_the_same_game));
    assert!(!greeting.plays_with(&Greeting::new()));
}

#[test]
fn whoever_waits_with_strangers_asks_for_them_until_the_game_begins_and_then_for_it() {
    let line = Scripted::default();
    let hello = Hello {
        is_open: true,
        ..HELLO
    };
    let mut far = Far::join(Box::new(line.clone()), hello);
    assert!(far.is_open());
    let asked = |code, is_open| {
        [ClientMsg::Hello(Hello {
            code,
            is_open,
            ..HELLO
        })]
    };
    let again = || [News::Lost("cut".into()), News::Open];
    assert_eq!(line.tell(&mut far, [News::Open]), asked(None, true));
    line.tell(
        &mut far,
        [News::Said(ServerMsg::Waiting(waiting(Some(45))))],
    );
    let code = Some(Code::nth(7));
    assert_eq!(line.tell(&mut far, again()), asked(code, true));
    let ServerMsg::Begin(begin) = begin(&host(against_each()), 0) else {
        unreachable!()
    };
    let begin = ServerMsg::Begin(Begin {
        is_open: true,
        ..begin
    });
    line.tell(&mut far, [News::Said(begin)]);
    assert!(far.is_open());
    assert_eq!(line.tell(&mut far, again()), asked(code, false));
}
