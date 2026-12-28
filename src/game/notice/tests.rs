//! What each change on screen sounds like, without an app.

use super::*;
use crate::game::lounge::Line;
use crate::game::manual::Topic;
use crate::game::menu::Entry;
use crate::game::online::form::Field;
use crate::sim::Cat;

const STILL: Seen = Seen {
    menu: Menu::Playing,
    told: None,
    worlds: 1,
    open: Open::Nothing,
    settings: Settings {
        world: crate::sim::WorldId::Temperate,
        difficulty: crate::sim::Difficulty::Standard,
        mode: crate::sim::Mode::Standard,
    },
    speed: 1,
    sound: Sound::On,
    is_muted: false,
    typed: None,
    room: None,
    cursor: None,
    look: None,
    scene: Scene::Other,
};

fn effects(before: Seen, now: Seen) -> Vec<Effect> {
    let cues = changes(&before, &now);
    cues.into_iter().map(|cue| cue.effect).collect()
}

#[test]
fn nothing_new_is_silent() {
    assert_eq!(effects(STILL, STILL), []);
}

#[test]
fn another_game_with_the_same_people_sounds_like_any_that_begins() {
    let first = Seen { worlds: 0, ..STILL };
    assert_eq!(effects(STILL, first), [Effect::Launch]);
    assert_eq!(effects(first, STILL), []);
    let title = Menu::default();
    let left = Seen {
        menu: title,
        ..first
    };
    assert_eq!(effects(STILL, left), [Effect::Back]);
    let menu = Menu::Lounge(Line::Ready, Cat::default());
    assert_eq!(effects(STILL, Seen { menu, ..first }), [Effect::Choose]);
}

#[test]
fn each_screen_before_a_game_sounds_what_was_done() {
    let race = |race| {
        Menu::Race(Cat {
            race,
            suit: Suit::Red,
        })
    };
    let on = |menu| Seen { menu, ..STILL };
    let heard = |before, now| effects(on(before), on(now));
    let title = Menu::default();
    assert_eq!(heard(title, Menu::Title(Entry::Manual)), [Effect::Move]);
    assert_eq!(heard(title, Menu::Suit(Suit::Red)), [Effect::Launch]);
    assert_eq!(heard(Menu::Suit(Suit::Red), title), [Effect::Back]);
    assert_eq!(
        heard(race(Race::Void), Menu::Suit(Suit::Red)),
        [Effect::Back]
    );
    assert_eq!(
        heard(Menu::Suit(Suit::Red), Menu::Suit(Suit::Blue)),
        [Effect::Move]
    );
    assert_eq!(
        heard(Menu::Suit(Suit::Red), race(Race::Orange)),
        [Effect::Choose, Effect::Call(Race::Orange)]
    );
    assert_eq!(
        heard(race(Race::Orange), race(Race::Void)),
        [Effect::Call(Race::Void)]
    );
    assert_eq!(heard(race(Race::Void), Menu::Playing), [Effect::Launch]);
    assert_eq!(heard(Menu::Playing, title), [Effect::Back]);
}

#[test]
fn the_way_to_a_server_sounds_once_a_step() {
    let cat = |race| Cat {
        race,
        suit: Suit::Red,
    };
    let lounge = |line, race| Seen {
        menu: Menu::Lounge(line, cat(race)),
        ..STILL
    };
    let boxed = Seen {
        menu: Menu::Title(Entry::Online),
        open: Open::Online(Field::Join),
        typed: Some((0, false)),
        ..STILL
    };
    let typed = |typed| Seen {
        typed: Some(typed),
        ..boxed
    };
    assert_eq!(effects(boxed, typed((1, false))), [Effect::Move]);
    let refused = [Effect::Refuse(Race::default())];
    assert_eq!(effects(boxed, typed((0, true))), refused);
    assert_eq!(effects(typed((0, true)), typed((0, true))), []);
    let title = Seen {
        menu: boxed.menu,
        ..STILL
    };
    let left = typed((4, false));
    assert_eq!(effects(title, left), [Effect::Choose], "its code is there");
    let there = lounge(Line::Suit, Race::Orange);
    assert_eq!(effects(boxed, there), [Effect::Choose]);
    assert_eq!(effects(there, boxed), [Effect::Back]);
    assert_eq!(
        effects(there, lounge(Line::Race, Race::Orange)),
        [Effect::Move]
    );
    let voice = [Effect::Call(Race::Void)];
    assert_eq!(effects(there, lounge(Line::Suit, Race::Void)), voice);
    let playing = Seen {
        menu: Menu::Playing,
        ..STILL
    };
    assert_eq!(effects(there, playing), [Effect::Launch]);
}

#[test]
fn people_who_come_go_and_get_ready_are_heard() {
    let room = |people: &[(Suit, bool)]| Seen {
        room: Some(Room {
            opening: STILL.settings.opening(),
            is_quick: false,
            people: array::from_fn(|at| people.get(at).copied()),
        }),
        ..STILL
    };
    let (red, blue, up) = ((Suit::Red, false), (Suit::Blue, false), (Suit::Red, true));
    let heard = |before, now| effects(before, now);
    assert_eq!(heard(STILL, room(&[red])), [Effect::GoIn]);
    assert_eq!(heard(room(&[red]), room(&[red, blue])), [Effect::GoIn]);
    assert_eq!(heard(room(&[up, blue]), room(&[blue])), [Effect::GoOut]);
    assert_eq!(heard(room(&[red]), room(&[up])), [Effect::Choose]);
    assert_eq!(heard(room(&[up]), room(&[red])), [Effect::Back]);
    assert_eq!(heard(room(&[red]), room(&[blue])), [Effect::Move]);
    assert_eq!(heard(room(&[red]), room(&[red])), []);
    assert_eq!(heard(room(&[red]), STILL), []);
}

#[test]
fn what_opens_closes_and_turns_sounds() {
    let manual = |page, under| Open::Manual { page, under };
    let heard = |before, now| {
        let on = |open| Seen { open, ..STILL };
        effects(on(before), on(now))
    };
    let (cover, keys) = (Page::Cover, Page::About(Topic::Keys));
    let [first, next] = [Topic::Keys, Topic::Winning].map(Page::Contents);
    assert_eq!(heard(Open::Nothing, Open::Pause(0)), [Effect::Choose]);
    assert_eq!(heard(Open::Pause(0), Open::Pause(1)), [Effect::Move]);
    assert_eq!(
        heard(Open::Pause(1), manual(cover, Some(1))),
        [Effect::Choose]
    );
    assert_eq!(
        heard(manual(cover, None), manual(keys, None)),
        [Effect::Page]
    );
    assert_eq!(
        heard(manual(first, None), manual(next, None)),
        [Effect::Move]
    );
    for page in [cover, keys] {
        let there = heard(manual(first, None), manual(page, None));
        let back = heard(manual(page, None), manual(first, None));
        assert_eq!([there, back], [[Effect::Page]; 2]);
    }
    assert_eq!(
        heard(manual(cover, Some(1)), Open::Pause(1)),
        [Effect::Back]
    );
    assert_eq!(heard(manual(cover, None), Open::Nothing), [Effect::Back]);
    assert_eq!(heard(Open::Nothing, Open::Settings(0)), [Effect::Choose]);
    assert_eq!(heard(Open::Settings(0), Open::Settings(1)), [Effect::Move]);
    assert_eq!(heard(Open::Settings(1), Open::Nothing), [Effect::Back]);
}

#[test]
fn a_box_that_moves_sounds_and_one_that_goes_does_not() {
    let (here, there) = (Some(PlotId::at(1, 1)), Some(PlotId::at(2, 1)));
    let rush = |cursor| Seen { cursor, ..STILL };
    assert_eq!(effects(rush(None), rush(here)), [], "it was put there");
    assert_eq!(effects(rush(here), rush(there)), [Effect::Move]);
    assert_eq!(effects(rush(there), rush(None)), []);
    let look = |look| Seen { look, ..STILL };
    assert_eq!(effects(look(None), look(here)), [Effect::Move], "a key did");
    assert_eq!(effects(look(here), look(there)), [Effect::Move]);
    assert_eq!(effects(look(there), look(None)), []);
}

#[test]
fn a_setting_and_the_sound_coming_on_sound() {
    let mut settings = STILL.settings;
    settings.mode = crate::sim::Mode::Quick;
    assert_eq!(effects(STILL, Seen { settings, ..STILL }), [Effect::Move]);
    assert_eq!(effects(STILL, Seen { speed: 2, ..STILL }), [Effect::Move]);
    let sound = Sound::Off;
    assert_eq!(effects(Seen { sound, ..STILL }, STILL), [Effect::Move]);
}

const YOURS: Stroll = Stroll {
    seat: SEAT,
    race: Race::Orange,
    is_in_port: true,
    has_human: true,
    beat: Some(3),
};

fn stroll(before: Stroll, now: Stroll) -> Option<Cue> {
    scene_changes(Scene::Turn(before), Scene::Turn(now))
}

#[test]
fn a_turn_starts_with_that_cats_call_and_a_rivals_is_quieter() {
    let turn = Scene::Turn(YOURS);
    let call = Cue::new(Effect::Call(Race::Orange));
    assert_eq!(scene_changes(Scene::Rush, turn), Some(call));
    let rival = Stroll {
        seat: SeatId(2),
        race: Race::Void,
        ..YOURS
    };
    let call = Cue {
        volume: 0.5,
        ..Cue::new(Effect::Call(Race::Void))
    };
    assert_eq!(stroll(YOURS, rival), Some(call));
    let heard = |before, now| scene_changes(before, now).map(|cue| cue.effect);
    assert_eq!(heard(Scene::Other, Scene::Rush), Some(Effect::Rush));
    assert_eq!(heard(Scene::Other, Scene::Bidding), Some(Effect::Bell));
    assert_eq!(heard(Scene::Bidding, Scene::Bidding), None);
}

#[test]
fn paws_and_boots_take_turns_and_are_softer_outside() {
    let at = |beat| Stroll {
        beat: Some(beat),
        ..YOURS
    };
    let heard = |beat| stroll(at(beat - 1), at(beat)).map(|cue| cue.effect);
    let steps: Vec<_> = (4..8).map(heard).collect();
    let (step, boot) = (Some(Effect::Step), Some(Effect::Boot));
    assert_eq!(steps, [step, boot, step, None]);
    assert_eq!(stroll(at(4), at(4)), None, "the same beat");
    let alone = |walker| Stroll {
        has_human: false,
        ..walker
    };
    assert_eq!(stroll(alone(at(4)), alone(at(5))), None);
    let stopped = Stroll {
        beat: None,
        ..YOURS
    };
    assert_eq!(stroll(at(4), stopped), None);
    let outside = |walker| Stroll {
        is_in_port: false,
        ..walker
    };
    let volume = |cue: Option<Cue>| cue.unwrap().volume;
    let inside = volume(stroll(at(3), at(4)));
    assert!(volume(stroll(outside(at(3)), outside(at(4)))) < inside);
    let door = |before, now| stroll(before, now).map(|cue| cue.effect);
    assert_eq!(door(at(3), outside(at(4))), Some(Effect::GoOut));
    assert_eq!(door(outside(at(3)), at(4)), Some(Effect::GoIn));
}
