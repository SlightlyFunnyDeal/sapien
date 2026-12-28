//! A room for people who don't know each other: when its game begins, who gets in, and
//! what they are told of each other.

use super::*;

/// 45 seconds, in ticks.
const CLOCK: usize = 900;
const NO: Contact = Contact::Denied(Denial::NoSuchGame);

/// People who don't know each other, in a room whose games go by `given`.
fn strangers(given: Rules) -> People {
    strangers_for(OPENING.mode, given)
}

/// The same, where the first of them wants this mode.
fn strangers_for(mode: Mode, given: Rules) -> People {
    let opening = Opening { mode, ..OPENING };
    let rules = opening.rules(&given);
    let room = Room::new(Code::nth(7), opening, given, SEED);
    People {
        rules,
        hall: Hall::new(room.among_strangers()),
        is_open: true,
        mode,
        clients: Vec::new(),
    }
}

/// So many of them who wait, the first of whom came just now.
fn waiting(count: u8) -> People {
    let mut people = strangers(Rules::standard());
    for (name, suit) in (0..count).zip(Suit::ALL) {
        people.come(name, suit);
    }
    people
}

/// Who plays from which seat, once the game has begun.
fn seated(people: &People) -> Option<[bool; SEATS]> {
    people.hall.look(|room| room.people())
}

/// Has somebody come who asks for the game by its code.
fn come_by_code(people: &mut People, name: u8) {
    people.is_open = false;
    people.come(name, Suit::Red);
    people.is_open = true;
    people.tick(1);
}

#[test]
fn a_game_begins_when_its_clock_has_run_whoever_came_meanwhile() {
    let mut people = waiting(1);
    assert_eq!(people.room(0).clock, Some(45));
    people.tick(CLOCK - 100);
    people.come(1, Suit::Red);
    assert_eq!(people.room(1).clock, Some(5), "it runs for all of them");
    assert_eq!(people.room(0).clock, Some(5));
    people.tick(88);
    assert_eq!((seated(&people), people.room(0).clock), (None, Some(1)));
    people.tick(10);
    assert_eq!(seated(&people), Some([true, true, false, false]));
    let suits = [0, 1].map(|name| people.view(name).colony.cats[0].suit);
    assert_eq!(suits, [Suit::Red, Suit::Blue]);
    assert!([0, 1].into_iter().all(|name| people.of(name).far.is_open()));
}

#[test]
fn four_begin_at_once() {
    let mut people = waiting(3);
    people.tick(CLOCK / 2);
    assert_eq!(seated(&people), None);
    people.come(3, Suit::Red);
    people.tick(2);
    assert_eq!(seated(&people), Some([true; 4]));
}

#[test]
fn two_begin_once_both_are_ready_and_one_waits_for_the_clock() {
    let mut people = waiting(1);
    people.choose(0, Choice::Ready, false);
    // Nor is it for the first of them to say.
    people.of(0).far.start();
    people.tick(20);
    assert_eq!(seated(&people), None, "others may come");
    people.come(1, Suit::Blue);
    people.tick(20);
    assert_eq!(seated(&people), None);
    people.choose(1, Choice::Ready, false);
    people.tick(3);
    assert_eq!(seated(&people), Some([true, true, false, false]));
}

#[test]
fn no_game_begins_for_people_who_are_gone_and_their_room_goes_soon() {
    let mut people = waiting(1);
    people.tick(CLOCK - 40);
    people.hall.cut(0, true);
    people.tick(60);
    assert_eq!(seated(&people), None);
    assert!(!people.is_done(), "they may be back in a moment");
    // Nobody is sent to somebody who may not come back.
    people.come(1, Suit::Blue);
    people.tick(1);
    assert_eq!(people.of(1).far.contact(), &NO);
    people.tick(GONE - 60);
    assert!(people.is_done());
}

#[test]
fn a_stranger_gets_a_bots_seat_in_the_first_two_rounds_and_none_later() {
    let mut people = waiting(1);
    people.tick(CLOCK + 2);
    people.until(0, |view| {
        view.colony.round == 2 && matches!(view.phase, Phase::Auction(_))
    });
    people.come(1, Suit::Red);
    people.tick(1);
    let view = people.view(1);
    assert_eq!((view.colony.round, view.people[0]), (2, true));
    // A bot has the seat of the first by now, so what is read waits for the second.
    people.until(1, |view| view.colony.round == 3);
    people.come(2, Suit::Red);
    people.tick(1);
    assert_eq!(people.of(2).far.contact(), &NO);
    // Whoever has a chair is let in whenever they come, by the code.
    come_by_code(&mut people, 1);
    assert_eq!(people.view(1).colony.round, 3);
}

#[test]
fn whoever_left_a_game_gets_another_and_keeps_the_chair() {
    let mut people = waiting(2);
    people.tick(CLOCK);
    people.hall.cut(1, true);
    people.tick(GONE + 5);
    let asks = |people: &People, name: u8| {
        let who = Who([name; 32]);
        people
            .hall
            .look(|room| room.welcome(who, cat(Suit::Red), OPENING.mode))
    };
    assert!(!asks(&people, 1), "there is no game for them here");
    assert_eq!(seated(&people), Some([true, false, false, false]));
    assert!(asks(&people, 2));
    let two_and_a_new_one = Some([true, false, true, false]);
    assert_eq!(seated(&people), two_and_a_new_one, "the second is not free");
    // With nobody at the table there is nothing to come to.
    for name in [0, 2] {
        people.hall.cut(name, true);
        people.hall.look(|room| room.lose(Who([name; 32])));
    }
    assert!(!asks(&people, 3));
}

#[test]
fn the_code_leads_back_and_nobody_else_in() {
    let mut people = waiting(2);
    come_by_code(&mut people, 5);
    assert_eq!(people.of(5).far.contact(), &NO);
    come_by_code(&mut people, 1);
    assert_eq!(people.room(1).you, 1);
    people.tick(CLOCK);
    come_by_code(&mut people, 5);
    assert_eq!(people.of(5).far.contact(), &NO, "nor once it is on");
    come_by_code(&mut people, 1);
    assert_eq!(people.of(1).far.contact(), &Contact::On);
}

#[test]
fn a_line_that_is_cut_while_they_wait_leads_back_also_into_the_game() {
    let mut people = waiting(2);
    people.hall.cut(1, true);
    people.tick(20);
    people.hall.cut(1, false);
    assert_eq!(people.room(1).you, 1);
    people.tick(CLOCK - 60);
    people.hall.cut(1, true);
    people.tick(60);
    assert_eq!(seated(&people), Some([true, true, false, false]));
    people.hall.cut(1, false);
    people.tick(2);
    let view = people.view(1);
    assert_eq!(view.colony.cats[0].suit, Suit::Blue, "their own chair");
}

#[test]
fn after_the_game_they_can_talk_for_as_long_and_no_other_begins() {
    let mut people = strangers(super::again::short());
    people.come(0, Suit::Red);
    people.come(1, Suit::Blue);
    people.tick(CLOCK + 1);
    assert_eq!(seated(&people), Some([true, true, false, false]));
    while people.hall.kept().is_empty() {
        people.press(0, Input::Act);
        people.press(1, Input::Act);
        people.tick(1);
    }
    people.tick(2);
    assert_eq!(people.view(0).phase, Phase::Over);
    assert_eq!(people.room(0).clock, Some(45));
    people.come(2, Suit::Red);
    people.tick(1);
    assert_eq!(people.of(2).far.contact(), &NO);
    people.of(1).heard.clear();
    people.of(0).far.speak(Phrase::Meow);
    for name in [0, 1] {
        people.choose(name, Choice::Ready, false);
    }
    people.tick(CLOCK - 20);
    assert_eq!(people.of(1).heard, [(0, Phrase::Meow)]);
    assert!(!people.is_done());
    assert_eq!(seated(&people), None);
    people.tick(20);
    assert!(people.is_done(), "though both are there");
    assert_eq!(seated(&people), None);
    assert_no_names(&people);
    // There is nothing to come back to, though they had a chair.
    come_by_code(&mut people, 0);
    people.tick(1);
    assert_eq!(people.of(0).far.contact(), &NO);
}

#[test]
fn nobody_is_told_what_a_stranger_goes_by() {
    let mut people = waiting(2);
    assert!(people.room(0).people.iter().all(|it| it.name == Name::NONE));
    people.tick(CLOCK);
    people.come(2, Suit::Red);
    people.tick(20);
    assert_eq!(people.of(0).far.names(), NAMES);
    come_by_code(&mut people, 1);
    people.tick(20);
    assert_no_names(&people);
}

/// They all said what they go by, and it is in nothing that anybody was told.
fn assert_no_names(people: &People) {
    let has_name = |frame: &Vec<u8>| frame.windows(2).any(|it| it == b"P-");
    assert!(!people.hall.frames().iter().any(has_name));
    let mut friends = People::playing(1);
    friends.tick(2);
    assert!(friends.hall.frames().iter().any(has_name), "it would show");
}

#[test]
fn a_campaign_is_for_those_who_want_one_and_any_other_game_for_the_rest() {
    for (mode, wants, is_welcome) in [
        (Mode::Campaign, Mode::Campaign, true),
        (Mode::Campaign, Mode::Standard, false),
        (Mode::Campaign, Mode::Quick, false),
        (Mode::Standard, Mode::Campaign, false),
        (Mode::Quick, Mode::Standard, true),
    ] {
        let mut people = strangers_for(mode, Rules::standard());
        people.come(0, Suit::Red);
        people.mode = wants;
        people.come(1, Suit::Blue);
        people.tick(1);
        let is_in = people.of(1).far.contact() == &Contact::On;
        assert_eq!(is_in, is_welcome, "{wants:?} for {mode:?}");
        // Nor does the first of them make it something else for the others.
        let mut seen = Vec::new();
        for _ in 0..4 {
            people.choose(0, Choice::Mode, false);
            seen.push(people.room(0).opening.mode == Mode::Campaign);
        }
        assert_eq!(seen, [mode == Mode::Campaign; 4]);
    }
}

/// The rules for campaigns whose worlds are over after a short round.
fn brief() -> Rules {
    let mut rules = Rules::standard();
    rules.rounds = 1;
    (rules.market.declare_ticks, rules.market.auction_ticks) = (10, 20);
    (rules.turn.wait_ticks, rules.turn.ticks) = (1, 60);
    rules
}

/// Plays on until `is_it` is so for the first of them, who alone touches a key.
fn play_on(people: &mut People, is_it: impl Fn(&View) -> bool) {
    for _ in 0..20_000 {
        let view = people.view(0);
        if is_it(&view) {
            return;
        }
        if view.phase.left_to_read().is_some() || turn(&view) == Some(YOU) {
            people.press(0, Input::Act);
        }
    }
    panic!("it never came");
}

/// Whether somebody has a chair.
fn knows(people: &People, name: u8) -> bool {
    people.hall.look(|room| room.knows(Who([name; 32])))
}

/// Two people of a campaign, of whom the second left on its first world, which is done.
fn deserted(mut people: People) -> People {
    people.come(0, Suit::Red);
    people.come(1, Suit::Blue);
    people.tick(CLOCK + 1);
    people.of(0).far.start();
    people.tick(2);
    play_on(&mut people, |view| matches!(view.phase, Phase::LandRush(_)));
    people.hall.cut(1, true);
    play_on(&mut people, |view| {
        view.colony.round == 0 && view.journey.nth() == 2
    });
    people
}

#[test]
fn whoever_is_gone_when_another_world_begins_has_lost_their_chair_to_the_next_who_comes() {
    let mut people = deserted(strangers_for(Mode::Campaign, brief()));
    assert!(knows(&people, 1), "until its first land rush");
    play_on(&mut people, |view| {
        view.colony.round == 1 && view.journey.nth() == 2
    });
    people.tick(2);
    assert!(knows(&people, 0) && !knows(&people, 1));
    // The next one has what the bots and the one before came to there.
    let before = people.view(0).journey.totals();
    people.come(2, Suit::Red);
    assert_eq!(seated(&people), Some([true, true, false, false]));
    let now = people.view(2);
    assert_eq!(now.journey.totals()[0], before[1]);
    assert_eq!(now.colony.cats[0].suit, Suit::Blue);
}

#[test]
fn on_a_later_world_a_stranger_is_in_time_until_its_second_round_too() {
    let mut rules = brief();
    rules.rounds = 3;
    let mut people = strangers_for(Mode::Campaign, rules);
    people.come(0, Suit::Red);
    people.tick(CLOCK + 2);
    for (name, is_in_time) in [(2, true), (3, false)] {
        play_on(&mut people, |view| {
            view.journey.nth() == 2 && view.colony.round == u32::from(name)
        });
        people.come(name, Suit::Red);
        people.tick(1);
        assert_eq!(people.of(name).far.contact() != &NO, is_in_time);
        assert_eq!(knows(&people, name), is_in_time);
    }
}

#[test]
fn whoever_is_there_keeps_their_chair_while_a_bot_plays_for_them() {
    let mut people = strangers_for(Mode::Campaign, brief());
    people.come(0, Suit::Red);
    people.come(1, Suit::Blue);
    people.tick(CLOCK + 1);
    // The second never touches a key, so a bot plays from their second turn on.
    play_on(&mut people, |view| {
        view.colony.round == 1 && view.journey.nth() == 3
    });
    people.tick(2);
    assert_eq!(seated(&people), Some([true, false, false, false]));
    assert!(knows(&people, 1));
}

#[test]
fn a_line_that_is_cut_as_another_world_begins_costs_nobody_their_chair() {
    let mut people = strangers_for(Mode::Campaign, brief());
    people.come(0, Suit::Red);
    people.come(1, Suit::Blue);
    people.tick(CLOCK + 1);
    let is_leaving = |view: &View| {
        let is_flight = matches!(view.phase, Phase::Departure(_));
        is_flight && view.colony.round == 0 && view.journey.nth() == 2
    };
    play_on(&mut people, is_leaving);
    let is_rush = |view: &View| matches!(view.phase, Phase::LandRush(_));
    while !is_rush(&people.view(0)) {
        // It is cut again and again, as on a bad line.
        people.hall.cut(1, true);
        people.hall.cut(1, false);
        people.hall.cut(1, true);
    }
    people.tick(2);
    assert!(knows(&people, 1), "they may be back in a moment");
}

#[test]
fn nobody_loses_a_chair_in_a_campaign_they_have_the_code_of() {
    let mut people = strangers_for(Mode::Campaign, brief());
    let opening = Opening {
        mode: Mode::Campaign,
        ..OPENING
    };
    people.hall = Hall::new(Room::new(Code::nth(7), opening, brief(), SEED));
    people.is_open = false;
    let mut people = deserted(people);
    play_on(&mut people, |view| {
        view.colony.round == 1 && view.journey.nth() == 3
    });
    people.tick(2);
    assert!(knows(&people, 1));
    people.come(1, Suit::Red);
    assert_eq!(seated(&people), Some([true, true, false, false]));
}
