//! A game on a server: who gets in, whose a seat is, and what goes on without them.

mod again;
mod phrases;
mod strangers;
mod waiting;

use super::hall::Hall;
use super::*;
use crate::sim::{Difficulty, Mode, Opening};

const OPENING: Opening = Opening {
    world: WorldId::Temperate,
    difficulty: Difficulty::Standard,
    mode: Mode::Quick,
};
const SEED: u64 = 0x1234_5678_9abc_def0;
/// 5 seconds, 10 minutes and a minute, in ticks.
const GONE: usize = 100;
const EMPTY: usize = 12_000;
const UNUSED: usize = 1200;

/// What the person with this number goes by.
fn name(who: u8) -> Name {
    format!("P-{who}").parse().unwrap()
}

const fn cat(suit: Suit) -> Cat {
    Cat {
        race: Race::Void,
        suit,
    }
}

fn hello(who: u8, cat: Cat) -> Hello {
    Hello {
        code: Some(Code::nth(7)),
        is_open: false,
        name: name(who),
        cat,
        opening: OPENING,
        is_quick: false,
    }
}

fn ruled(given: Rules) -> Hall {
    Hall::new(Room::new(Code::nth(7), OPENING, given, SEED))
}

/// People at the ends of lines into one room, by the number each goes by.
struct People {
    hall: Hall,
    rules: Rules,
    /// Whether they want to play with strangers.
    is_open: bool,
    /// What they would open a game with.
    mode: Mode,
    clients: Vec<Client>,
}

struct Client {
    name: u8,
    far: Far,
    /// What they heard anybody say: from which seat, or in the waiting room which of those
    /// there.
    heard: Vec<(u8, Phrase)>,
    /// What they saw first and last.
    first: Option<View>,
    seen: Option<View>,
}

impl People {
    fn new() -> Self {
        Self::by(Rules::standard())
    }

    /// People in a room whose games go by `given`.
    fn by(given: Rules) -> Self {
        Self {
            rules: OPENING.rules(&given),
            hall: ruled(given),
            is_open: false,
            mode: OPENING.mode,
            clients: Vec::new(),
        }
    }

    /// Somebody comes, or comes back with a new program.
    fn come(&mut self, name: u8, suit: Suit) {
        self.clients.retain(|client| client.name != name);
        let line = Box::new(self.hall.line(name));
        self.clients.push(Client {
            name,
            far: Far::join(
                line,
                Hello {
                    is_open: self.is_open,
                    opening: Opening {
                        mode: self.mode,
                        ..OPENING
                    },
                    ..hello(name, cat(suit))
                },
            ),
            heard: Vec::new(),
            first: None,
            seen: None,
        });
        self.tick(1);
    }

    /// `count` people, whose game has begun.
    fn playing(count: u8) -> Self {
        let mut people = Self::new();
        for (name, suit) in (0..count).zip(Suit::ALL) {
            people.come(name, suit);
        }
        people.of(0).far.start();
        people.tick(2);
        people
    }

    fn of(&mut self, name: u8) -> &mut Client {
        let mut clients = self.clients.iter_mut();
        clients.find(|client| client.name == name).unwrap()
    }

    /// Lets ticks pass while everybody watches and nobody touches a key.
    fn tick(&mut self, ticks: usize) {
        for _ in 0..ticks {
            for client in &mut self.clients {
                client.far.pass(TICK);
                let heard = client.far.take_heard().into_iter();
                client
                    .heard
                    .extend(heard.map(|(who, _, phrase)| (who, phrase)));
                for update in client.far.next(&self.rules) {
                    let said = update.said.iter().map(|(seat, phrase)| (seat.0, *phrase));
                    client.heard.extend(said);
                    client.first.get_or_insert_with(|| update.view.clone());
                    client.seen = Some(update.view);
                }
            }
            self.hall.tick();
        }
    }

    fn view(&mut self, name: u8) -> View {
        self.tick(1);
        self.of(name).seen.clone().expect("the game is on")
    }

    /// Plays on until `is_it` is so for what `name` sees, who goes on from everything there
    /// is to read.
    fn until(&mut self, name: u8, is_it: impl Fn(&View) -> bool) {
        for _ in 0..40_000 {
            let view = self.view(name);
            if is_it(&view) {
                return;
            }
            if view.phase.left_to_read().is_some() {
                self.press(name, Input::Act);
            }
        }
        panic!("it never came");
    }

    fn is_done(&self) -> bool {
        self.hall.look(|room| room.is_done())
    }

    fn room(&mut self, name: u8) -> Waiting {
        self.tick(2);
        let far = &self.of(name).far;
        assert_eq!(far.contact(), &Contact::On);
        far.room().expect("it has not begun").clone()
    }

    fn waiting(&mut self, name: u8) -> (Vec<Suit>, u8) {
        let Waiting { people, you, .. } = self.room(name);
        (people.iter().map(|it| it.cat.suit).collect(), you)
    }

    /// Has somebody go on to the next of these, or back.
    fn choose(&mut self, name: u8, what: Choice, is_back: bool) {
        self.of(name).far.choose(what, is_back);
    }

    fn press(&mut self, name: u8, input: Input) {
        let client = self.of(name);
        let at = client.seen.as_ref().map_or(0, |view| view.tick);
        client.far.say(input, at);
    }
}

/// Whose turn it is, counted from who looks.
fn turn(view: &View) -> Option<SeatId> {
    view.phase.turn().map(|turn| turn.seat)
}

const YOU: SeatId = SeatId::FIRST;

#[test]
fn everybody_in_a_game_hears_the_names_and_so_of_whoever_comes_late() {
    let mut people = People::playing(2);
    people.tick(5);
    let none = Name::NONE;
    assert_eq!(people.of(0).far.names(), [name(0), name(1), none, none]);
    assert_eq!(people.of(1).far.names(), [name(1), none, none, name(0)]);
    people.come(7, Suit::Red);
    people.tick(3);
    assert_eq!(people.of(0).far.names(), [name(0), name(1), name(7), none]);
    assert_eq!(people.of(7).far.names(), [name(7), none, name(0), name(1)]);
    // Whoever is gone keeps the seat, and so the name on it.
    people.hall.cut(1, true);
    people.tick(GONE + 5);
    assert_eq!(people.of(0).far.names(), [name(0), name(1), name(7), none]);
}

#[test]
fn a_fifth_finds_no_chair_and_a_stranger_no_game_that_is_over() {
    let mut people = People::new();
    for (name, suit) in (0..4).zip(Suit::ALL) {
        people.come(name, suit);
    }
    people.come(9, Suit::Red);
    people.tick(1);
    assert_eq!(people.of(9).far.contact(), &Contact::Denied(Denial::Full));
    people.of(0).far.start();
    people.tick(3);
    people.come(8, Suit::Red);
    people.tick(1);
    assert_eq!(people.of(8).far.contact(), &Contact::Denied(Denial::Full));
}

#[test]
fn a_cut_line_stops_the_cat_and_after_five_seconds_a_bot_plays_until_they_are_back() {
    let mut people = People::playing(2);
    people.until(1, |view| turn(view) == Some(YOU));
    let cat = people.view(1).colony.cats[0];
    people.press(1, EAST);
    people.until(1, |view| view.walking.is_some());
    people.tick(4);
    people.hall.cut(1, true);
    let place = |people: &mut People| people.view(0).phase.turn().map(|turn| turn.place);
    people.tick(2);
    let stands = place(&mut people);
    people.tick(GONE - 7);
    assert_eq!(place(&mut people), stands);
    assert_eq!(people.view(0).people, [true, true, false, false]);
    people.tick(4);
    assert_eq!(people.view(0).people, [true, false, false, false]);

    people.tick(300);
    let missed = people.of(1).seen.clone().unwrap().tick;
    people.hall.cut(1, false);
    people.tick(3);
    let (one, other) = (people.view(0), people.view(1));
    assert_eq!(one.people, [true, true, false, false]);
    assert_eq!(other.colony.cats[0], cat);
    assert!(other.tick > missed + 300, "it went on without them");
    people.press(1, EAST);
    people.until(1, |view| view.walking.is_some() || turn(view) != Some(YOU));
}

#[test]
fn a_line_that_says_nothing_for_five_seconds_is_taken_to_be_cut() {
    let mut people = People::playing(2);
    let who = Who([1; 32]);
    let silent = people.clients.pop().unwrap();
    assert_eq!(silent.name, 1);
    people.tick(GONE - 10);
    assert!(people.hall.look(|room| room.is_here(who)));
    people.tick(11);
    assert!(!people.hall.look(|room| room.is_here(who)));
    assert_eq!(people.view(0).people, [true, false, false, false]);
    // Whoever only watches says where they are, and is heard.
    people.tick(3 * GONE);
    assert!(people.hall.look(|room| room.is_here(Who([0; 32]))));
}

#[test]
fn after_two_turns_without_a_key_a_bot_plays_and_they_watch_until_a_key() {
    let mut people = People::playing(2);
    // One turn without a key, one with, and two without. What they do at a table between
    // them doesn't count.
    for (at, is_touched) in [(1, false), (2, true), (3, false), (4, false)] {
        people.until(1, |view| turn(view) == Some(YOU));
        assert!(people.view(1).people[0], "turn {at}");
        if is_touched {
            people.press(1, EAST);
            people.press(1, STOP);
        }
        // Nor does what somebody else does in it.
        people.press(0, EAST);
        people.press(0, STOP);
        people.until(1, |view| turn(view) != Some(YOU));
        people.tick(3);
        assert_eq!(people.view(1).people[0], at < 4, "turn {at}");
    }
    let before = people.view(1).tick;
    people.tick(2 * GONE);
    assert!(people.view(1).tick > before + 200, "they still see it");
    assert!(!people.view(0).people[1]);
    people.of(1).far.back();
    people.tick(3);
    assert!(people.view(1).people[0] && people.view(0).people[1]);
}

const STOP: Input = Input::Walk(None);

#[test]
fn a_late_friend_gets_a_bots_seat_as_it_stands_and_never_somebodys() {
    let mut people = People::playing(2);
    people.until(0, |view| view.colony.round == 2);
    people.hall.cut(1, true);
    people.tick(GONE + 5);
    let before = people.view(0);
    people.come(5, Suit::Red);
    people.tick(2);
    let late = people.view(5);
    assert_eq!(
        late.colony.cats[0], before.colony.cats[2],
        "not the seat of 1"
    );
    assert_eq!(late.people, [true, false, true, false]);
    assert_eq!(late.colony.round, 2);
    people.come(6, Suit::Red);
    people.come(7, Suit::Red);
    people.tick(1);
    assert_eq!(people.of(7).far.contact(), &Contact::Denied(Denial::Full));
    people.hall.cut(1, false);
    people.tick(2);
    assert_eq!(people.view(1).people, [true; SEATS]);
}

#[test]
fn a_game_stands_still_while_nobody_is_there_and_is_given_up_after_ten_minutes() {
    let mut people = People::playing(2);
    people.tick(50);
    people.hall.cut(1, true);
    people.tick(20);
    let left = people.view(0);
    people.hall.cut(0, true);
    for _ in 0..EMPTY - 10 {
        people.hall.tick();
    }
    assert!(!people.is_done());
    people.hall.cut(0, false);
    people.tick(2);
    let back = people.view(0);
    assert!(back.tick <= left.tick + 5, "{} {}", back.tick, left.tick);
    assert_eq!(back.people, [true, true, false, false], "nor was 1 missed");
    people.tick(GONE);
    assert_eq!(people.view(0).people, [true, false, false, false]);

    people.hall.cut(0, true);
    for _ in 0..EMPTY {
        assert!(!people.is_done());
        people.hall.tick();
    }
    assert!(people.is_done());
}

#[test]
fn a_room_nobody_has_played_in_is_given_up_after_a_minute() {
    let mut people = People::new();
    people.come(0, Suit::Red);
    people.tick(2 * EMPTY);
    assert!(!people.is_done(), "they wait");
    people.hall.cut(0, true);
    people.tick(UNUSED - 10);
    assert!(!people.is_done());
    people.hall.cut(0, false);
    assert_eq!(
        people.waiting(0),
        (vec![Suit::Red], 0),
        "the code still leads there"
    );
    people.hall.cut(0, true);
    people.tick(UNUSED);
    assert!(people.is_done());
}

/// Four people play a game to its end. The line of one is cut for a while, and another
/// leaves in the last round.
fn whole_game() -> People {
    let mut people = People::playing(4);
    let mut keys = [3, 5, 7, 11];
    let (mut ticks, mut has_left) = (0, false);
    while !matches!(people.view(0).phase, Phase::Over) {
        ticks += 1;
        assert!(ticks < 80_000);
        for (name, keys) in (0..4).zip(&mut keys) {
            if ticks % 9 == 0 {
                let input = random_input(keys);
                people.press(name, input);
            }
        }
        match ticks {
            3000 => people.hall.cut(2, true),
            3400 => people.hall.cut(2, false),
            _ => {}
        }
        let view = people.view(0);
        if !has_left && view.colony.round == 5 && matches!(view.phase, Phase::Auction(_)) {
            people.hall.cut(3, true);
            has_left = true;
        }
    }
    people.tick(3);
    people
}

#[test]
fn four_people_finish_a_game_one_of_them_after_a_cut_line() {
    let mut people = whole_game();
    for name in 0..3 {
        let view = people.view(name);
        assert_eq!(view.phase, Phase::Over);
        assert!(view.humans.is_some());
    }
    let kept = people.hall.kept();
    let [finished] = &kept[..] else {
        panic!("{} games", kept.len());
    };
    assert_eq!(
        finished.log.seated.len(),
        3,
        "two bots, and one of them again"
    );
    let is_person = |player: Player| matches!(player, Player::Person(_));
    assert_eq!(finished.players.map(is_person), [true; 4]);
    let again = finished.again(&Rules::standard());
    assert_eq!(again.mark(), finished.mark);
    assert_eq!(again.phase(), &Phase::Over);
    let file = finished.packed();
    assert_eq!(Kept::opened(&file).as_ref(), Some(finished));
    let mut other = file[..file.len() - 8].to_vec();
    other[0] += 1;
    other.extend(digest(DIGEST, &other).to_le_bytes());
    assert_eq!(Kept::opened(&other), None, "it is in another format");

    // Whoever has the seed can work out everything that is hidden.
    let seed = postcard::to_allocvec(&SEED).unwrap();
    let has = |frame: &[u8], secret: &[u8]| frame.windows(secret.len()).any(|it| it == secret);
    assert!(has(&file, &seed));
    let is_told = |secret: &[u8]| people.hall.frames().iter().any(|frame| has(frame, secret));
    assert!(
        ![&seed[..], &[1; 32], &[2; 32], &[3; 32]]
            .into_iter()
            .any(is_told)
    );
}

#[test]
fn a_new_line_is_measured_anew() {
    let mut room = Room::new(Code::nth(7), OPENING, Rules::standard(), SEED);
    let who = Who([1; 32]);
    room.enter(who, Name::NONE, cat(Suit::Red)).unwrap();
    room.hear(who, &ClientMsg::Start);
    let lag = |room: &mut Room| match room.tick().pop() {
        Some((_, ServerMsg::Tick(tick))) => tick.lag,
        other => panic!("{other:?}"),
    };
    for _ in 0..30 {
        lag(&mut room);
    }
    room.hear(who, &ClientMsg::At(5));
    assert_eq!(lag(&mut room), 25);
    room.lose(who);
    room.enter(who, Name::NONE, cat(Suit::Red)).unwrap();
    assert_eq!(lag(&mut room), 0);
}
