//! The bottom line's words for what just happened.

use super::super::play::{SEAT, name};
use super::super::words::{some, version};
use super::{Kind, harvest};
use crate::sim::{Deed, Event, Good, Mood, Odds, PlotId, Refusal, SeatId, View};

/// What there is to say when the humans rise.
pub(in crate::game) const RISEN: &str =
    "Some of the humans have left their work. They did not ask.";

/// What there is to say when a beacon lights up.
pub(super) const BEACON: &str =
    "A salvage beacon is blinking. It belongs to whoever gets there first.";

/// What comes after the lines that are told nearly every round, or for every human.
const MILK_BAR: [&str; 3] = [
    "Nobody asks what for.",
    "It calls you a regular.",
    "You leave a paw print on the receipt.",
];
const BANK: [&str; 3] = [
    "You have been a customer since before banks.",
    "It is your bank.",
    "It thanks you for the loan of your money.",
];
const PLACED: [&str; 3] = [
    "It has been told it likes it.",
    "It asks where the break room is.",
    "It holds the tool by the correct end.",
];
const LATE: [&str; 3] = [
    "It had other plans.",
    "It has cancelled something called a weekend.",
    "You explain that it is an honour.",
];

/// For how long something is news.
pub(super) fn kind(event: Event, view: &View) -> Kind {
    match event {
        Event::Harvested | Event::Short { .. } | Event::Stolen { .. } | Event::Sabotaged { .. } => {
            Kind::Harvest
        }
        Event::BeaconLit => Kind::Beacon,
        Event::MoodChanged { .. }
        | Event::Auctioned { .. }
        | Event::Escaped { owner: SEAT, .. }
        | Event::Salvaged { .. }
        | Event::Interest { seat: SEAT, .. }
        | Event::Fed { seat: SEAT, .. } => Kind::Lasting,
        _ if is_ours_incited(event, view) => Kind::Lasting,
        _ => Kind::Passing,
    }
}

/// Whether something is told for twice the usual time, as it comes at a moment when one
/// looks elsewhere.
pub(super) const fn is_long(event: Event) -> bool {
    matches!(event, Event::Auctioned { .. } | Event::MoodChanged { .. })
}

/// Whether a rival stirs up a human of this client's.
fn is_ours_incited(event: Event, view: &View) -> bool {
    let Event::Did {
        seat,
        deed: Deed::Incite,
        plot: Some(plot),
    } = event
    else {
        return false;
    };
    seat != SEAT && view.colony.plot(plot).owner == Some(SEAT)
}

/// How the humans' new mood shows. Whoever can't tell the whispers' colours
/// apart has it from here.
const fn turned(from: Mood, to: Mood) -> &'static str {
    let is_worse = to as u8 > from as u8;
    match to {
        Mood::Calm => "The whispers have stopped. This is put down to good management.",
        Mood::Uneasy if is_worse => {
            "The calm is wearing off, and the humans whisper. It is probably nothing."
        }
        Mood::Uneasy => "The whispers are down to a few. This is filed as a success.",
        Mood::Angry if is_worse => "The whispers are angry now. A survey says morale is fine.",
        Mood::Angry => "The humans look at you again. Not for long, and not kindly.",
        Mood::Furious => "The whispers are furious, and nobody looks at you. It is a phase.",
    }
}

/// The bottom line for something that happened and whom it happened to, if it
/// is this client's business.
pub(super) fn tell(event: Event, view: &View) -> Option<(SeatId, String)> {
    let round = view.colony.round as usize;
    Some(match event {
        Event::Won {
            seat: SEAT,
            credits,
        } => {
            let rest = version(MILK_BAR, round);
            (SEAT, format!("The Milk Bar pays you {credits}. {rest}"))
        }
        Event::Won { seat, credits } => (
            seat,
            format!("The Milk Bar pays {} {credits}.", name(seat, view)),
        ),
        Event::Interest {
            seat: SEAT,
            credits,
        } => {
            let rest = version(BANK, round);
            (SEAT, format!("The bank pays you {credits}. {rest}"))
        }
        Event::Claimed { seat: SEAT, .. } => {
            (SEAT, "The plot is yours. The paperwork agrees.".into())
        }
        Event::Auctioned { won, .. } => sold(won, view),
        Event::Refused {
            seat: SEAT,
            refusal,
        } => (SEAT, refused(refusal)?.into()),
        Event::Did {
            seat: SEAT,
            deed,
            plot,
        } => (SEAT, done(deed, plot, view)),
        Event::Did { seat, .. } if is_ours_incited(event, view) => {
            let who = name(seat, view);
            (
                seat,
                format!("{who} had a word with your human. It whispers now."),
            )
        }
        Event::Short {
            seat: SEAT,
            good,
            units,
        } => (SEAT, short(good, units)),
        Event::Harvested => (SEAT, harvest(view)),
        Event::BeaconLit if view.colony.beacon.is_some() => (SEAT, BEACON.into()),
        Event::Salvaged { seat, credits } => (seat, salvaged(seat, credits, view)),
        _ => return of_humans(event, view),
    })
}

/// The bottom line for what the humans did, or what was done to them.
fn of_humans(event: Event, view: &View) -> Option<(SeatId, String)> {
    Some(match event {
        Event::Rose(_) => (SEAT, RISEN.into()),
        Event::Fed { seat: SEAT, units } => {
            let some = some(Good::Nepeta, units);
            (SEAT, format!("Your humans had soup. It took {some}."))
        }
        Event::MoodChanged { from, to } => (SEAT, turned(from, to).into()),
        Event::Stolen {
            seat: SEAT,
            good,
            units,
        } => (SEAT, stolen(good, units)),
        Event::Sabotaged { seat: SEAT, plot } => (SEAT, sabotaged(view.colony.plot(plot).job())),
        Event::Strayed(SEAT) => {
            let text = "Your human went to look for its phone. You let it.";
            (SEAT, text.into())
        }
        Event::Strayed(seat) => {
            let text = format!("{}'s human went to look for its phone.", name(seat, view));
            (seat, text)
        }
        Event::Caught { seat: SEAT, .. } => (
            SEAT,
            "One human has been restructured. It is Rations now.".into(),
        ),
        Event::Escaped {
            owner: SEAT,
            good,
            units,
            ..
        } => {
            let text = match units {
                0 => "Your human got away. You had nothing for it to take.".into(),
                _ => format!("Your human got away with {}.", some(good, units)),
            };
            (SEAT, text)
        }
        Event::Escaped {
            owner,
            hunter: SEAT,
            ..
        } => (owner, format!("{}'s human got away.", name(owner, view))),
        _ => return None,
    })
}

/// What the salvage came to, and whose it is.
fn salvaged(seat: SeatId, credits: i32, view: &View) -> String {
    match seat {
        SEAT => format!("The salvage is yours, and always was. It fetches {credits}."),
        _ => format!(
            "{} has the salvage. It fetches {credits}.",
            name(seat, view)
        ),
    }
}

/// What became of the plot for sale.
fn sold(won: Option<(SeatId, i32)>, view: &View) -> (SeatId, String) {
    match won {
        Some((SEAT, price)) => {
            let text = format!("The plot is yours for {price}. There are no refunds.");
            (SEAT, text)
        }
        Some((seat, price)) => {
            let text = format!("{} pays {price} for the plot.", name(seat, view));
            (seat, text)
        }
        None => (SEAT, "Nobody wanted the plot. It took it well.".into()),
    }
}

fn stolen(good: Good, units: i32) -> String {
    let some = some(good, units);
    format!("{some} has gone missing. The humans are helping to look.")
}

fn sabotaged(job: Option<Good>) -> String {
    let job = job.map_or("", Good::name);
    format!("One of your {job} plots stands still. Nobody was near it.")
}

fn short(good: Good, units: i32) -> String {
    match good {
        Good::Rations => {
            let some = some(good, units);
            format!("You were {some} short. The unfed don't work.")
        }
        _ => format!("{units} of your plots had too little Power. They made nothing."),
    }
}

/// Why the key did nothing, or `None` where the line says it already.
pub(in crate::game) const fn refused(refusal: Refusal) -> Option<&'static str> {
    Some(match refusal {
        Refusal::Nothing => return None,
        Refusal::Taken => "That plot is taken.",
        Refusal::HandsFull => "You have something with you already.",
        Refusal::NoHumansLeft => "The Depot is out of humans. More are on their way.",
        Refusal::TooDear => "You can't afford that. The clerk puts it back.",
        Refusal::NoAlloy => "The Vet only takes Alloy, and you are short of it.",
        Refusal::NoHuman => "They would like to see a human first. The Depot has them.",
        Refusal::Unequipped => "No outfit, no job. The Outfitters are in the base.",
        Refusal::Buried => "Nobody works late under sand. This one needs fetching.",
        Refusal::Done => "That has been done already.",
        Refusal::Rebuilt => "There is nothing left to improve. The Vet has checked.",
        Refusal::LastRound => "This is the last round. The human goes home on time.",
        Refusal::NotYours => "This plot is not yours. It is being looked into.",
        Refusal::Yours => "This one is yours. It hears enough from you already.",
        Refusal::NobodyHere => "There is no human here to ask.",
    })
}

/// What the Informant says about the next round.
pub(in crate::game) const fn told(tip: Odds) -> &'static str {
    match tip {
        Odds::None => "Trouble next round? Out of the question, says the Informant.",
        Odds::Slim => "Trouble next round? The Informant would be surprised. A little.",
        Odds::Fair => "Trouble next round? The Informant would not be surprised.",
        Odds::High => "Trouble next round? The Informant expects it, and has begun to pack.",
        Odds::Certain => "Trouble next round? Certain. The Informant has already packed.",
    }
}

/// What The Vet has done for a human after so many visits.
const fn improved(upgrades: u8) -> &'static str {
    match upgrades {
        0 | 1 => "The human has been improved. It has an arm to prove it.",
        2 => "The human has been improved again. It is quicker on the stairs.",
        _ => "The Vet has run out of human to improve. What is left still blinks.",
    }
}

fn done(deed: Deed, plot: Option<PlotId>, view: &View) -> String {
    match deed {
        Deed::Buy => "One human. It follows you. It needs an outfit.".into(),
        Deed::Equip(job) => format!("Equipped for {}. The corridor leads outside.", job.name()),
        Deed::Upgrade => improved(view.phase.turn().map_or(1, |turn| turn.hands.upgrades())).into(),
        Deed::Survey => "The survey kit goes with you. Any plot will do.".into(),
        Deed::Place => {
            let rest = version(PLACED, view.colony.jobs(SEAT).count());
            format!("The human is at work. {rest}")
        }
        Deed::PickUp => "The human comes along. It packed quickly.".into(),
        Deed::Read => {
            let rich = plot.and_then(|plot| view.colony.plot(plot).richness);
            format!("Nepeta here: {} of 4. Only you know.", rich.unwrap_or(0))
        }
        Deed::Ask => view.tip.map_or("", told).into(),
        Deed::Incite => "You told the human what it is paid. It is thinking about it.".into(),
        Deed::Overwork => {
            let plots = view.colony.plots.iter();
            let late = plots.filter(|plot| plot.owner == Some(SEAT) && plot.is_overworked());
            // The count starts again each round, and most stop at one or two.
            let at = view.colony.round as usize + late.count();
            format!("The human will work late. {}", version(LATE, at))
        }
        Deed::Inspect { was_plotting: true } => {
            "It was planning something. It says it has stopped.".into()
        }
        Deed::Inspect {
            was_plotting: false,
        } => "It is working. It seems surprised to be asked.".into(),
        Deed::Drink => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::play::Play;
    use crate::sim::{Cat, Rules, Worker};

    #[test]
    fn each_change_of_mood_has_a_line_of_its_own() {
        let moods = [Mood::Calm, Mood::Uneasy, Mood::Angry, Mood::Furious];
        let changes = moods
            .into_iter()
            .flat_map(|from| moods.map(|to| (from, to)))
            .filter(|(from, to)| from != to);
        let mut lines: Vec<_> = changes
            .map(|(from, to)| (to as u8, turned(from, to)))
            .collect();
        lines.sort_unstable();
        lines.dedup();
        // One when it ends calm or furious, and two for those between.
        assert_eq!(lines.len(), 6);
        lines.dedup_by_key(|(_, line)| *line);
        assert_eq!(lines.len(), 6);
    }

    #[test]
    fn what_is_told_again_and_again_is_not_the_same_each_time() {
        let mut view = Play::new(Rules::standard(), 7, Cat::default())
            .view()
            .clone();
        let mut heard = Vec::new();
        for at in 0..4 {
            view.colony.round = at as u32 + 1;
            let mut human = Worker::new(Good::Power);
            human.is_overworked = true;
            view.colony.plots[at].owner = Some(SEAT);
            view.colony.plots[at].human = Some(human);
            view.colony.plots[at + 4].owner = Some(SeatId(1));
            view.colony.plots[at + 4].human = Some(human);
            let did = |deed| Event::Did {
                seat: SEAT,
                deed,
                plot: None,
            };
            let (seat, credits) = (SEAT, 40);
            let events = [
                Event::Won { seat, credits },
                Event::Interest { seat, credits },
                did(Deed::Place),
                did(Deed::Overwork),
            ];
            heard.push(events.map(|event| tell(event, &view).unwrap().1));
        }
        assert_eq!(heard[0], heard[3], "three of each");
        for line in 0..4 {
            assert_ne!(heard[0][line], heard[1][line]);
            assert_ne!(heard[1][line], heard[2][line]);
            assert_ne!(heard[2][line], heard[0][line]);
        }
        // One of yours at work, and late: a rival's count for nothing.
        assert!(heard[0][2].ends_with(PLACED[1]) && heard[0][3].ends_with(LATE[2]));
    }

    #[test]
    fn soup_is_told_to_whose_nepeta_it_took() {
        let play = Play::new(Rules::standard(), 7, Cat::default());
        let view = play.view();
        let fed = |seat| Event::Fed { seat, units: 3 };
        let told = |seat| tell(fed(seat), view);
        let line = "Your humans had soup. It took 3 Nepeta.";
        assert_eq!(told(SEAT), Some((SEAT, line.into())));
        assert_eq!(told(SeatId(1)), None);
        assert_eq!(kind(fed(SEAT), view), Kind::Lasting);
    }

    #[test]
    fn a_rival_s_word_with_your_human_is_told_and_with_another_s_is_not() {
        let play = Play::new(Rules::standard(), 7, Cat::default());
        let (mut view, plot) = (play.view().clone(), PlotId(0));
        let event = |deed| Event::Did {
            seat: SeatId(1),
            deed,
            plot: Some(plot),
        };
        for (owner, is_told) in [(SEAT, true), (SeatId(2), false)] {
            view.colony.plots[0].owner = Some(owner);
            let news = tell(event(Deed::Incite), &view);
            assert_eq!(news.is_some(), is_told);
            let is_lasting = kind(event(Deed::Incite), &view) == Kind::Lasting;
            assert_eq!(is_lasting, is_told);
            assert_eq!(tell(event(Deed::Overwork), &view), None);
        }
    }

    #[test]
    fn whoever_gets_away_is_told_to_their_owner_and_their_hunter() {
        let play = Play::new(Rules::standard(), 7, Cat::default());
        let escape = |owner, hunter, units| Event::Escaped {
            owner: SeatId(owner),
            hunter: SeatId(hunter),
            good: Good::Alloy,
            units,
        };
        let told = |owner, hunter, units| {
            let news = tell(escape(owner, hunter, units), play.view());
            news.map_or(String::new(), |(_, text)| text)
        };
        assert_eq!(told(0, 2, 3), "Your human got away with 3 Alloy.");
        assert!(told(0, 0, 0).ends_with("nothing for it to take."));
        assert!(told(1, 0, 3).ends_with("'s human got away."));
        assert_eq!(told(1, 2, 3), "");
        let kind = |owner| kind(escape(owner, 0, 3), play.view());
        assert_eq!([kind(0), kind(1)], [Kind::Lasting, Kind::Passing]);
    }

    #[test]
    fn everyone_is_told_who_has_the_salvage() {
        let play = Play::new(Rules::standard(), 7, Cat::default());
        let line = |seat| salvaged(seat, 100, play.view());
        let event = Event::Salvaged {
            seat: SEAT,
            credits: 100,
        };
        let kinds = [event, Event::BeaconLit].map(|event| kind(event, play.view()));
        assert_eq!(kinds, [Kind::Lasting, Kind::Beacon]);
        assert!(line(SEAT).starts_with("The salvage is yours"));
        assert!(line(SeatId(1)).contains(" has the salvage. It fetches 100."));
    }

    #[test]
    fn what_the_humans_take_and_break_is_told_to_whom_it_happens() {
        let play = Play::new(Rules::standard(), 7, Cat::default());
        let (good, units, plot) = (Good::Alloy, 1, PlotId(0));
        for (seat, is_told) in [(SEAT, true), (SeatId(2), false)] {
            for event in [
                Event::Stolen { seat, good, units },
                Event::Sabotaged { seat, plot },
            ] {
                assert_eq!(tell(event, play.view()).is_some(), is_told, "{event:?}");
            }
        }
    }
}
