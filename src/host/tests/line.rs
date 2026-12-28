//! Both ends of a line: what somebody far away is shown, and what the game makes of what
//! they ask for.

use std::fmt::Debug;
use std::io;
use std::sync::{Arc, Mutex};

use serde::de::DeserializeOwned;

use super::*;
use crate::host::guest::Company;
use crate::sim::{Place, Position, UprisingStage};

const YOU: SeatId = SeatId::FIRST;

/// A line that can be looked at while it is used, and on which everything travels as
/// bytes.
#[derive(Debug, Clone)]
struct Watched {
    slow: Arc<Mutex<Slow>>,
    /// The lag each update came with.
    lags: Arc<Mutex<Vec<u64>>>,
}

/// The message as it comes out at the other end, which has to be the one that went in.
fn sent<M: Serialize + DeserializeOwned + PartialEq + Debug>(message: &M) -> M {
    let mut bytes = Vec::new();
    write(&mut bytes, message).unwrap();
    let came = read(&mut bytes.as_slice()).unwrap();
    assert_eq!(&came, message);
    came
}

/// The lag and the update a tick was told with.
fn tick(message: &ServerMsg) -> (u8, &Update) {
    match message {
        ServerMsg::Tick(tick) => (tick.lag, &tick.update),
        other => panic!("{other:?}"),
    }
}

impl Line for Watched {
    fn send(&mut self, message: ClientMsg) {
        self.slow.lock().unwrap().send(sent(&message));
    }

    fn poll(&mut self) -> Option<News> {
        let News::Said(message) = self.slow.lock().unwrap().poll()? else {
            panic!("a line without a network neither opens nor breaks");
        };
        self.lags.lock().unwrap().push(tick(&message).0.into());
        Some(News::Said(sent(&message)))
    }

    fn pass(&mut self, elapsed: Duration) {
        self.slow.lock().unwrap().pass(elapsed);
    }
}

/// Rules by which the humans rise soon and something happens to everyone before their
/// turn.
fn restless() -> Rules {
    let mut rules = Rules::standard();
    rules.unrest.start = 9000;
    rules.uprising.share = 100;
    rules.incidents.chance = 1000;
    rules
}

fn opened() -> Host {
    let world = World::of(WorldId::Temperate);
    Host::new(restless(), &world, against_each(), 7)
}

fn far(round_trip: Duration) -> (Far, Watched) {
    let watched = Watched {
        slow: Arc::new(Mutex::new(Slow::new(opened(), round_trip))),
        lags: Arc::default(),
    };
    (Far::new(Box::new(watched.clone())), watched)
}

/// Every tick of the game at the other end, played again: what it had for the person, and
/// what happened.
fn truth(watched: &Watched) -> Vec<Update> {
    let slow = watched.slow.lock().unwrap();
    let mut again = opened();
    let mut all = Vec::new();
    again.replay(slow.host.log(), |host, events| {
        let (view, events) = (host.view(YOU), events.to_vec());
        all.push(quiet(view, events));
    });
    assert_eq!(again.mark(), slow.host.mark(), "it can be played again");
    all
}

/// Where your own cat or cursor is, and whether it has to wait there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Yours {
    Turn(Place, u16),
    Hunt(Position, u16),
    Rush(PlotId),
}

fn yours(view: &View) -> Option<Yours> {
    match &view.phase {
        Phase::Turn(turn) if turn.seat == YOU => Some(Yours::Turn(turn.place, turn.reading)),
        Phase::Uprising(uprising) => match uprising.stage {
            UprisingStage::Hunt(hunt) if hunt.seat == YOU => Some(Yours::Hunt(hunt.at, hunt.rest)),
            _ => None,
        },
        Phase::LandRush(rush) if !rush.has_plot[0] => Some(Yours::Rush(rush.cursors[0])),
        _ => None,
    }
}

/// How often your cat or cursor had moved between what was known and what was shown, in a
/// turn, a hunt and a land rush. Checks on the way that it is then where it was shown.
fn moved(shown: &[Update], truth: &[Update], lags: &[u64]) -> [u32; 3] {
    let mut moved = [0; 3];
    // Until it is known how long the line is, nothing can be foreseen.
    let settled = lags.iter().rposition(|lag| Some(lag) != lags.last());
    let settled = settled.map_or(0, |at| at + 1);
    for update in shown {
        let tick = update.view.tick as usize;
        let lag = lags[tick - 1];
        let later = tick + lag as usize;
        let Some(then) = truth.get(later - 1) else {
            break;
        };
        // Nobody can know that a pounce will hit.
        let has_caught = truth[tick..later].iter().any(|update| {
            let events = &mut update.events.iter();
            events.any(|event| matches!(event, Event::Caught { seat: YOU, .. }))
        });
        let known = yours(&truth[tick - 1].view);
        let (Some(now), Some(is)) = (yours(&update.view), yours(&then.view)) else {
            continue;
        };
        if tick <= settled
            || has_caught
            || std::mem::discriminant(&now) != std::mem::discriminant(&is)
        {
            continue;
        }
        assert_eq!(now, is, "tick {tick}, {lag} ahead");
        assert_eq!(update.view.walking, then.view.walking);
        let kind = match now {
            Yours::Turn(..) => 0,
            Yours::Hunt(..) => 1,
            Yours::Rush(_) => 2,
        };
        moved[kind] += u32::from(known != Some(now));
    }
    moved
}

#[test]
fn your_cat_is_shown_where_the_server_has_it_later() {
    let rules = restless();
    for (millis, lag) in [(0, 0), (100, 1), (250, 5), (1000, 19)] {
        let (mut far, watched) = far(Duration::from_millis(millis));
        let (mut shown, mut keys) = (Vec::new(), 7);
        for step in 0..16_000 {
            far.pass(TICK);
            shown.extend(far.next(&rules));
            let at = shown.last().map_or(0, |update: &Update| update.view.tick);
            if step % 5 == 0 {
                far.say(random_input(&mut keys), at);
            }
        }
        let lags = watched.lags.lock().unwrap().clone();
        assert_eq!(lags.last(), Some(&lag));
        let moved = moved(&shown, &truth(&watched), &lags);
        if millis == 0 {
            assert_eq!(moved, [0; 3], "nothing is on its way");
        } else {
            assert!(
                moved.iter().all(|times| *times > 30),
                "{millis} ms: {moved:?}"
            );
        }
    }
}

#[test]
fn a_line_is_measured_while_nobody_asks_for_anything() {
    let (mut far, watched) = far(Duration::from_millis(250));
    for _ in 0..100 {
        far.pass(TICK);
        far.next(&restless());
    }
    assert_eq!(watched.lags.lock().unwrap().last(), Some(&5));
}

#[test]
fn nothing_that_happens_is_lost_or_told_twice() {
    let rules = restless();
    let (mut far, watched) = far(Duration::from_millis(150));
    let (mut told, mut keys, mut at) = (Vec::new(), 7, 0);
    let mut jumps = 0;
    for step in 0..9000 {
        far.pass(TICK * (1 + step % 2) / 2);
        // Now and then nothing is shown for a while, and then far too much waits.
        let is_stuck = step % 600 < 40;
        let updates = if is_stuck {
            Vec::new()
        } else {
            far.next(&rules)
        };
        jumps += u32::from(updates.len() > 1);
        for update in updates {
            assert_eq!(update.view.tick, at + 1, "each has what happened in it");
            at = update.view.tick;
            told.extend(update.events);
        }
        if step % 5 == 0 {
            far.say(random_input(&mut keys), at);
        }
    }
    assert!(jumps >= 10, "it caught up {jumps} times");
    let truth = truth(&watched);
    let happened = truth.into_iter().take(at as usize);
    let happened: Vec<_> = happened.flat_map(|update| update.events).collect();
    assert!(happened.len() > 100);
    assert_eq!(told, happened);
}

#[test]
fn what_piled_up_is_worked_off_a_little_faster() {
    let rules = restless();
    let (mut far, _) = far(Duration::ZERO);
    let mut paces = Vec::new();
    for _ in 0..4 {
        paces.push(far.pace());
        far.pass(TICK);
    }
    assert_eq!(paces, [1.0, 1.0, 1.1, 1.2]);
    let ticks: Vec<_> = (0..4).flat_map(|_| far.next(&rules)).collect();
    let ticks: Vec<_> = ticks.iter().map(|update| update.view.tick).collect();
    assert_eq!((ticks, far.pace()), (vec![1, 2, 3, 4], 1.0));
}

#[test]
fn a_seat_is_told_a_tick_as_if_it_were_the_first() {
    let rules = restless();
    let players = [STEWARD, STEWARD, PERSON, PERSON];
    let mut host = Host::new(rules, &World::of(WorldId::Temperate), players, 7);
    let mut guest = Guest::default();
    guest.hear(&ClientMsg::At(0), 3);
    let mut others = 0;
    for _ in 0..4000 {
        for (seat, update) in host.tick() {
            let tick = guest.tell(seat, NAMES, update.clone());
            let told = tick.update;
            assert_eq!(tick.lag, 3);
            assert_eq!(told.view, update.view.turned_to(seat));
            let people = [true, seat == SeatId(2), false, seat == SeatId(3)];
            assert_eq!(told.view.people, people);
            let events: Vec<_> = update.events.iter().map(|it| it.turned_to(seat)).collect();
            others += u32::from(events != update.events);
            assert_eq!(told.events, events);
        }
    }
    assert!(others > 0, "somebody was named");
}

/// What a guest has played, in each of the ticks from `now` on.
fn played(guest: &mut Guest, now: u64, ticks: u64) -> Vec<Vec<Input>> {
    (now..now + ticks).map(|tick| guest.due(tick)).collect()
}

const STOP: Input = Input::Walk(None);

#[test]
fn a_walk_is_as_long_as_it_was_on_screen() {
    let mut guest = Guest::default();
    guest.hear(&ClientMsg::At(100), 105);
    // One key took 5 ticks, and the next only 3.
    guest.hear(&ClientMsg::Input(EAST, 110), 115);
    guest.hear(&ClientMsg::Input(STOP, 112), 115);
    let expected = [vec![EAST], vec![], vec![STOP], vec![]];
    assert_eq!(played(&mut guest, 115, 4), expected);
    // One that takes longer is played as it comes, and what follows waits as long.
    guest.hear(&ClientMsg::Input(EAST, 120), 128);
    guest.hear(&ClientMsg::Input(STOP, 121), 128);
    assert_eq!(played(&mut guest, 128, 3), [vec![EAST], vec![STOP], vec![]]);
}

#[test]
fn a_line_that_got_faster_is_taken_to_be_as_long_as_it_lately_was() {
    let mut guest = Guest::default();
    let mut lag = |took: u64, times: u32| {
        for _ in 0..times {
            guest.hear(&ClientMsg::At(1000), 1000 + took);
        }
        let (view, events) = (opened().view(YOU), Vec::new());
        guest.tell(YOU, NAMES, quiet(view, events)).lag
    };
    assert_eq!(lag(6, 1), 6);
    assert_eq!(lag(5, 39), 6);
    assert_eq!(
        lag(6, 1),
        6,
        "it was as long again, so the count starts anew"
    );
    assert_eq!(lag(3, 1), 6);
    assert_eq!(lag(2, 38), 6);
    assert_eq!(lag(2, 1), 3, "the slowest of the last forty");
    assert_eq!(lag(2, 39), 3);
    assert_eq!(lag(2, 1), 2);
}

#[test]
fn what_makes_no_sense_only_harms_who_says_it() {
    let mut guest = Guest::default();
    let far_off = [u64::MAX, u64::MAX - 1, 0, 5000];
    for at in far_off {
        guest.hear(&ClientMsg::Input(EAST, at), 1000);
        guest.hear(&ClientMsg::At(at), u64::MAX);
    }
    let all: usize = played(&mut guest, 1000, 61).iter().map(Vec::len).sum();
    assert_eq!(all, 4, "nothing waits longer than 3 seconds");
    let mut guest = Guest::default();
    for _ in 0..100_000 {
        guest.hear(&ClientMsg::Input(EAST, 2000), 2000);
    }
    let played = played(&mut guest, 2000, 61);
    let each: Vec<_> = played.iter().map(Vec::len).collect();
    assert_eq!(each[..17], [[16; 16].as_slice(), &[0]].concat());
}

#[test]
fn a_message_that_is_too_long_cut_off_or_nonsense_is_refused() {
    let mut bytes = Vec::new();
    write(&mut bytes, &ClientMsg::Input(EAST, 300)).unwrap();
    write(&mut bytes, &ClientMsg::At(7)).unwrap();
    let mut stream = bytes.as_slice();
    let mut next = || read::<ClientMsg>(&mut stream).map_err(|error| error.kind());
    assert_eq!(next(), Ok(ClientMsg::Input(EAST, 300)));
    assert_eq!(next(), Ok(ClientMsg::At(7)));
    assert_eq!(next(), Err(io::ErrorKind::UnexpectedEof));

    let refused = |bytes: &[u8]| read::<ClientMsg>(&mut &*bytes).unwrap_err().kind();
    assert_eq!(refused(&bytes[..6]), io::ErrorKind::UnexpectedEof);
    assert_eq!(
        refused(&[1, 0, 1, 0]),
        io::ErrorKind::InvalidData,
        "64 kB and one"
    );
    assert_eq!(refused(&[0, 0, 1, 0]), io::ErrorKind::UnexpectedEof);
    assert_eq!(refused(&[2, 0, 0, 0, 9, 9]), io::ErrorKind::InvalidData);
    assert_eq!(refused(&[0, 0, 0, 0]), io::ErrorKind::InvalidData);
}

/// Whether a bot has the turn or the hunt in a game against each of them.
fn is_bots(phase: &Phase) -> bool {
    phase.acting().is_some_and(|seat| seat != YOU)
}

#[test]
fn in_a_hurry_a_bots_turn_is_two_ticks_at_a_time_and_nothing_else_is() {
    let mut host = opened();
    let mut guest = Guest::default();
    let mut shown = std::collections::VecDeque::from([0; 3]);
    let company = Company {
        names: NAMES,
        said: Vec::new(),
    };
    let (mut told, mut before, mut doubled) = (Vec::new(), host.view(YOU), [0; 2]);
    let (mut lags, mut ended) = (Vec::new(), 0);
    let whole = restless().events.ticks;
    for _ in 0..5000 {
        let at = shown.pop_front().unwrap();
        let message = if before.phase.left_to_read().is_some() {
            ClientMsg::Input(Input::Act, at)
        } else {
            ClientMsg::At(at)
        };
        guest.hear(&message, host.log().ticks());
        let guests = vec![(YOU, &mut guest)];
        let message = guest::tick(&mut host, &company, guests, true).remove(0);
        let (lag, Update { view, events, .. }) = tick(&message);
        shown.push_back(view.tick);
        lags.push(lag);
        told.extend(events.clone());
        let passed = view.tick - before.tick;
        match (is_bots(&before.phase), is_bots(&view.phase)) {
            (true, true) => assert_eq!(passed, 2),
            (false, _) => assert_eq!(passed, 1),
            (true, false) => assert!(passed <= 2),
        }
        let is_hunt = matches!(view.phase, Phase::Uprising(_));
        doubled[usize::from(is_hunt)] += u32::from(passed == 2);
        if let (true, Phase::Happening { scene, .. }) = (is_bots(&before.phase), &view.phase) {
            assert_eq!(*scene, whole, "what comes after it goes at its own pace");
            ended += 1;
        }
        before = view.clone();
    }
    assert!(doubled.iter().all(|times| *times > 30), "{doubled:?}");
    assert!(ended > 0);
    // Each of its messages took two calls.
    assert!(
        lags[10..].iter().all(|lag| *lag == 2),
        "no longer than it is"
    );

    let mut again = opened();
    let mut happened = Vec::new();
    again.replay(host.log(), |_, events| happened.extend(events.to_vec()));
    assert_eq!(told, happened, "both ticks are told");
    assert_eq!(again.mark(), host.mark());
}
