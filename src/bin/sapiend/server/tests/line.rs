//! What a line is told when it is slower than the game.

use sapien::host::{Begin, Host, Phrase, Player, Tick, Update, Waiting};
use sapien::sim::{Event, SeatId, World};

use super::*;

/// What a tick tells somebody nobody has named anybody to.
fn tick(update: Update) -> ServerMsg {
    let names = [Name::NONE; 4];
    ServerMsg::Tick(Box::new(Tick {
        lag: 0,
        names,
        update,
    }))
}

#[test]
fn a_slow_line_misses_views_and_nothing_that_happened_or_was_said() {
    let world = World::of(WorldId::Temperate);
    let temper = sapien::bots::Temper::Steward;
    let mut players = [Player::Bot(temper); 4];
    players[0] = Player::Person(CAT);
    let mut host = Host::new(Rules::standard(), &world, players, 7);
    let (to, mut outbox) = channel(OUTBOX);
    let mut line = Line::new(comer(1), to);
    let (mut all, mut heard, mut ticks) = (Vec::new(), Vec::new(), Vec::new());
    let (mut said, mut words) = (Vec::new(), Vec::new());
    let mut hear = |message| match message {
        ServerMsg::Tick(tick) => {
            ticks.push(tick.update.view.tick);
            heard.extend(tick.update.events);
            words.extend(tick.update.said);
        }
        other => panic!("{other:?}"),
    };
    let first = host.log().ticks();
    for at in 0..2000 {
        if at % 20 == 0 {
            host.handle(SeatId::FIRST, Input::Act);
        }
        let (_, mut update) = host.tick().pop().unwrap();
        all.extend(update.events.clone());
        if at % 60 == 0 {
            update.said = vec![(SeatId(2), Phrase::ALL[at / 60 % 6])];
        }
        said.extend(update.said.clone());
        line.tell(tick(update));
        // They hear one in seventy at first, and then everything that still comes.
        if at % 70 == 0 {
            hear(outbox.try_recv().unwrap());
        }
    }
    while let Ok(message) = outbox.try_recv() {
        hear(message);
        line.catch_up();
    }
    assert!(all.len() > 50, "{}", all.len());
    assert_eq!(heard, all);
    assert_eq!(words, said);
    assert!(ticks.is_sorted() && ticks.len() < 60, "{ticks:?}");
    assert_eq!(
        ticks.last(),
        Some(&(first + 2000)),
        "the last one always comes"
    );
}

#[test]
fn whoever_was_too_slow_for_the_beginning_hears_of_it_as_it_is_now() {
    let world = World::of(WorldId::Temperate);
    let players = [Player::Person(CAT); 4];
    let mut host = Host::new(Rules::standard(), &world, players, 7);
    let (to, mut outbox) = channel(1);
    let mut line = Line::new(comer(1), to);
    line.tell(ServerMsg::Denied(Denial::Full));
    let mut tick = |names| {
        let (_, update) = host.tick().swap_remove(0);
        let lag = 0;
        Box::new(Tick { lag, names, update })
    };
    let none = [Name::NONE; 4];
    let mut now = tick(none);
    now.update.events = vec![Event::BeaconLit];
    line.tell(ServerMsg::Begin(Begin {
        code: Code::nth(7),
        opening: OPENING,
        nth: 0,
        is_open: false,
        now,
    }));
    let names = [none[0], "ANN".parse().unwrap(), none[2], none[3]];
    let mut last = tick(names);
    last.update.events.push(Event::SoldOut);
    line.tell(ServerMsg::Tick(last.clone()));
    outbox.try_recv().unwrap();
    line.catch_up();
    let Ok(ServerMsg::Begin(begin)) = outbox.try_recv() else {
        panic!("it has to begin");
    };
    last.update.events.insert(0, Event::BeaconLit);
    assert_eq!(begin.now, last);
}

/// Nobody but one person in the waiting room, who is the given one of them.
fn room(you: u8) -> ServerMsg {
    ServerMsg::Waiting(Waiting {
        code: Code::nth(7),
        opening: OPENING,
        is_quick: false,
        people: Vec::new(),
        you,
        clock: None,
    })
}

#[test]
fn what_is_said_in_the_waiting_room_is_dropped_for_a_slow_line() {
    let (to, mut outbox) = channel(1);
    let mut line = Line::new(comer(1), to);
    let word = |who| ServerMsg::Said(who, None, Phrase::Meow);
    // The first is on its way, and the next too late.
    line.tell(word(0));
    line.tell(word(1));
    line.tell(room(0));
    line.tell(word(2));
    let mut come = Vec::new();
    while let Ok(message) = outbox.try_recv() {
        come.push(message);
        line.catch_up();
    }
    assert_eq!(come, [word(0), room(0)]);
    line.tell(room(1));
    line.tell(word(3));
    assert_eq!(outbox.try_recv(), Ok(room(1)));
    line.catch_up();
    assert!(outbox.try_recv().is_err(), "nor does it come later");
}

/// The first ticks of a game, as the person in the first seat is told of them.
fn ticks() -> [Box<Tick>; 5] {
    let world = World::of(WorldId::Temperate);
    let mut host = Host::new(Rules::standard(), &world, [Player::Person(CAT); 4], 7);
    std::array::from_fn(|at| {
        let (_, mut update) = host.tick().swap_remove(0);
        // Something else happens in each.
        let (seat, credits) = (SeatId::FIRST, at as i32);
        update.events = vec![Event::Won { seat, credits }];
        let (lag, names) = (0, [Name::NONE; 4]);
        Box::new(Tick { lag, names, update })
    })
}

#[tokio::test]
async fn a_slow_line_hears_how_a_game_ended_and_then_of_the_room_and_the_next() {
    let ticks = ticks();
    let (code, opening) = (Code::nth(7), OPENING);
    let begin = |now| {
        ServerMsg::Begin(Begin {
            code,
            opening,
            nth: 1,
            is_open: false,
            now,
        })
    };
    let (to, mut outbox) = channel(1);
    let mut line = Line::new(comer(1), to);
    line.tell(ServerMsg::Tick(ticks[0].clone()));
    for tick in &ticks[1..3] {
        line.tell(ServerMsg::Tick(tick.clone()));
    }
    line.tell(room(0));
    line.tell(room(1));
    line.tell(begin(ticks[3].clone()));
    line.tell(ServerMsg::Tick(ticks[4].clone()));
    line.close(Denial::Closing);
    let mut told = Vec::new();
    while let Some(message) = outbox.recv().await {
        told.push(message);
    }
    // The later of two ticks, with what happened in both.
    let both = |first: &Tick, then: &Tick| {
        let mut both = then.clone();
        let events = first.update.events.iter().chain(&then.update.events);
        both.update.events = events.copied().collect();
        Box::new(both)
    };
    let expected = [
        ServerMsg::Tick(ticks[0].clone()),
        ServerMsg::Tick(both(&ticks[1], &ticks[2])),
        room(1),
        begin(both(&ticks[3], &ticks[4])),
        ServerMsg::Denied(Denial::Closing),
    ];
    assert_eq!(told, expected);
}

#[tokio::test]
async fn what_a_game_said_last_arrives_after_it_is_gone() {
    let words: Vec<_> = (0..5).map(|at| Denial::Version(at.to_string())).collect();
    // Which half of a line is asked first is up to chance.
    for _ in 0..30 {
        let (mut theirs, ours) = duplex(4096);
        let (mut heard, mut said) = split(ours);
        let ((to, knocks), (tells, from)) = (channel(9), channel(9));
        let ends = async {
            for why in &words {
                tells.try_send(ServerMsg::Denied(why.clone())).unwrap();
            }
            drop((knocks, tells));
            // What they say finds nobody any more.
            let start = pack(&ClientMsg::Start).unwrap();
            theirs.write_all(&start).await.unwrap();
        };
        let (done, ()) = tokio::join!(play(Way { line: 1, to, from }, &mut heard, &mut said), ends);
        done.unwrap();
        drop((heard, said));
        let mut all = Vec::new();
        theirs.read_to_end(&mut all).await.unwrap();
        let expected = words
            .iter()
            .map(|why| pack(&ServerMsg::Denied(why.clone())).unwrap());
        assert_eq!(all, expected.collect::<Vec<_>>().concat());
    }
}

#[tokio::test(start_paused = true)]
async fn a_line_that_takes_nothing_is_given_up() {
    // What they were told is more than their end takes, and they never read it.
    let (_theirs, ours) = duplex(8);
    let (mut heard, mut said) = split(ours);
    let ((to, _knocks), (tells, from)) = (channel(9), channel(9));
    tells.try_send(room(0)).unwrap();
    let start = Instant::now();
    let done = play(Way { line: 1, to, from }, &mut heard, &mut said).await;
    assert!(done.is_err());
    let took = start.elapsed().as_secs();
    assert!((29..32).contains(&took), "{took}");
}
