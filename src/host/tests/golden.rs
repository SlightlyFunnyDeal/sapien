//! One fixed game on each world and one of each other mode, which have to come out the
//! same natively and as wasm, and which a version is known by, with how everything is laid
//! out that goes over a line or into a file.

use serde_reflection::{Samples, Tracer, TracerConfig};

use super::log::FORMAT;
use super::wire::{GAME, numbers};
use super::*;
use crate::sim::{
    Cause, Clock, ColonyEvent, Deed, Difficulty, Event, Gain, Good, Hands, Lot, Mode, Mood, Odds,
    Opening, Place, Plotting, Refusal, Side, Stage, Terrain, UprisingStage,
};

/// How all of these and whatever is in them are laid out, as text. It panics when an enum in
/// them is not one of these itself, so none can be forgotten.
macro_rules! layout {
    ($($kind:ty),* $(,)?) => {{
        // A text that is a code and a name.
        let config = TracerConfig::default().default_string_value("BKQT".into());
        let (mut tracer, samples) = (Tracer::new(config), Samples::new());
        $(tracer.trace_type::<$kind>(&samples).unwrap();)*
        format!("{:?}", tracer.registry().unwrap())
    }};
}

/// How everything is laid out that goes over a line.
fn said() -> String {
    layout![
        ClientMsg, ServerMsg, Input, Direction, Choice, Phrase, Denial, Phase, Event, Clock,
        Place, Hands, Result<Deed, Refusal>, Deed, Refusal, Cause, Gain, Side, Lot, Stage,
        UprisingStage, ColonyEvent, Mood, Odds, Plotting, Good, Terrain, WorldId, Difficulty,
        Mode, Race, Suit,
    ]
}

/// How a game that is kept is laid out.
fn kept() -> String {
    layout![
        Kept, Player, Temper, Input, Direction, WorldId, Difficulty, Mode, Race, Suit
    ]
}

#[test]
fn a_new_layout_of_a_kept_game_has_a_new_format() {
    // When this fails, add 1 to the format and put the new number here. Adding 1 also
    // tells versions apart that differ in something the fixed games don't come to.
    assert_eq!(
        (FORMAT, digest(DIGEST, kept().as_bytes())),
        (3, 3_595_405_537_407_683_537)
    );
}

/// Takes a message as it goes over a line into a hash.
fn written(so_far: u64, message: &impl Serialize) -> u64 {
    digest(so_far, &pack(message).unwrap())
}

/// What tells a code and a name from any other text, which a layout doesn't show.
fn letters() -> String {
    let each = || (0..=127_u8).map(char::from);
    let codes = each().map(|it| it.to_string().repeat(Code::LENGTH).parse::<Code>());
    let names = each().map(|it| it.to_string().repeat(Name::LONGEST).parse::<Name>());
    format!("{:?}{:?}", Vec::from_iter(codes), Vec::from_iter(names))
}

/// A person with restless fingers against one bot of each temper, one of which somebody
/// takes the place of for a while: how many worlds they came to, and a hash of everything
/// the people said and were told over a line until the game was over, and of the game as it
/// is kept, after that of what came `before`. What happened is added to `seen`.
fn game((mode, world): (Mode, WorldId), before: u64, seen: &mut Vec<Event>) -> (usize, u64) {
    let opening = Opening {
        world,
        mode,
        ..Opening::default()
    };
    let (rules, players) = (opening.rules(&Rules::standard()), against_each());
    let mut host = Host::new(rules, &World::of(world), players, 1);
    let (mut told, mut keys) = (before, 7_u32);
    let guest = Guest::default();
    let mut tick = 0;
    while host.view(SeatId(0)).phase != Phase::Over {
        match tick {
            1_000 => host.hand_over(SeatId(2), PERSON),
            9_000 => host.hand_over(SeatId(2), players[2]),
            _ => {}
        }
        if tick % 12 == 0 {
            let input = random_input(&mut keys);
            told = written(told, &ClientMsg::Input(input, tick));
            host.handle(SeatId(0), input);
        }
        for (seat, update) in host.tick() {
            seen.extend(&update.events);
            let tick = Box::new(guest.tell(seat, NAMES, update));
            told = written(told, &ServerMsg::Tick(tick));
        }
        tick += 1;
    }
    let kept = Kept {
        opening,
        players,
        log: host.log().clone(),
        mark: host.mark(),
    };
    let worlds = host.view(SeatId(0)).journey.done.len();
    (worlds, digest(told, &kept.packed()))
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen_test::wasm_bindgen_test)]
#[cfg_attr(not(target_arch = "wasm32"), test)]
fn a_game_is_the_same_natively_and_in_wasm() {
    let texts = [said(), kept(), numbers(), letters()];
    let mut all = texts.iter().fold(DIGEST, written);
    let mut seen = Vec::new();
    let standard = WorldId::ALL.map(|id| ((Mode::Standard, id), 1));
    let more = [
        ((Mode::Quick, WorldId::Temperate), 1),
        ((Mode::Campaign, WorldId::Volcanic), 3),
    ];
    for (which, expected) in standard.into_iter().chain(more) {
        let (worlds, told) = game(which, all, &mut seen);
        assert_eq!(worlds, expected, "{which:?}");
        all = told;
    }
    let is_sale = |event: &Event| matches!(event, Event::Auctioned { won: Some(_), .. });
    assert!(seen.iter().any(is_sale));
    for event in ColonyEvent::ALL.map(Event::Happened) {
        assert!(seen.contains(&event), "no {event:?}");
    }
    // A change to the rules, the bots, what goes over a line or what is kept changes it:
    // check that both targets agree on the new one, and put it there. The next release is
    // then a new minor version.
    assert_eq!(all, GAME);
}
