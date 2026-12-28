//! The words for what happens to the whole colony, and to this client's trader.

use crate::game::overlay::Said;
use crate::game::play::{Play, SEAT};
use crate::game::words::{some, spelled};
use crate::sim::{Cause, Clock, ColonyEvent, Gain, Happening, Incident, Turn};

/// What the top line calls an event.
pub(in crate::game) const fn headline(event: ColonyEvent) -> &'static str {
    match event {
        ColonyEvent::SolarFlare => "SOLAR FLARE",
        ColonyEvent::CropBlight => "CROP BLIGHT",
        ColonyEvent::GravityQuake => "GRAVITY QUAKE",
        ColonyEvent::RaiderFleet => "RAIDER FLEET",
        ColonyEvent::SupplyShuttle => "SUPPLY SHUTTLE",
        ColonyEvent::HumanHoliday => "HUMAN HOLIDAY",
        ColonyEvent::UnionDrive => "UNION DRIVE",
        ColonyEvent::Flood
        | ColonyEvent::Sandstorm
        | ColonyEvent::Jailbreak
        | ColonyEvent::Overgrowth
        | ColonyEvent::Eruption
        | ColonyEvent::DeepFreeze
        | ColonyEvent::Collision => "CAT ASTROPHE",
    }
}

/// What the bottom line says of an event: what it does, and how it is taken.
pub(in crate::game) fn what_happened(happening: &Happening, play: &Play) -> String {
    let rules = &play.rules().events;
    match happening.event {
        ColonyEvent::SolarFlare => {
            let more = rules.flare;
            format!("A solar flare. Power plots make {more} more. It was not for you.")
        }
        ColonyEvent::CropBlight => happening.struck.first().map_or_else(
            || "A blight has come for the crops. There are none. It left a card.".into(),
            |plot| {
                let row = ROWS[usize::from(plot.row())];
                format!("Blight in the {row} row. Its Rations plots make nothing this round.")
            },
        ),
        ColonyEvent::GravityQuake => {
            let left = rules.quake;
            let more = if play.rules().has_nepeta {
                "Nepeta has moved."
            } else {
                "The cats landed on their feet."
            };
            format!("Gravity slipped. Alloy plots make {left}% of the usual. {more}")
        }
        ColonyEvent::RaiderFleet => {
            "Raiders took all the Alloy in the store. They have asked for a receipt.".into()
        }
        ColonyEvent::SupplyShuttle => {
            "A supply shuttle is in. The Depot is full of humans, who thought it was a tour.".into()
        }
        ColonyEvent::HumanHoliday => {
            let less = rules.holiday;
            format!("The humans are on holiday. Nobody granted it. Every plot makes {less} less.")
        }
        ColonyEvent::UnionDrive => dues(play.view().colony.jobs(SEAT).count(), rules.dues),
        ColonyEvent::Flood => {
            "The river is over its banks. Plots beside it make nothing. The cats are indoors."
                .into()
        }
        ColonyEvent::Sandstorm => sand(happening.struck.len()),
        ColonyEvent::Jailbreak => gate(play),
        ColonyEvent::Overgrowth => growth(happening),
        ColonyEvent::Eruption => lava(happening),
        ColonyEvent::DeepFreeze => {
            "A deep freeze. What no vent keeps warm makes nothing. The cats have found the vents."
                .into()
        }
        ColonyEvent::Collision => rock(happening, play.rules().has_nepeta),
    }
}

/// What creepers cover.
fn growth(happening: &Happening) -> String {
    let what = match happening.struck.len() {
        0 => "It found no Power plot to grow on, and is looking for one.",
        1 => "It covers the one Power plot, which makes nothing this round.",
        _ => "It covers every Power plot, and they make nothing this round.",
    };
    format!("The jungle has grown. {what}")
}

/// Where a rock came down, if anybody was at work.
fn rock(happening: &Happening, has_nepeta: bool) -> String {
    let Some(hit) = happening.struck.first() else {
        return "A rock went by. Nobody was at work to see it.".into();
    };
    let row = ROWS[usize::from(hit.row())];
    let left = if has_nepeta {
        "There is Nepeta in the hole."
    } else {
        "The hole is empty."
    };
    format!("A rock hit the {row} row. The plots round it make nothing. {left}")
}

/// What came out of the ground, if anybody was at work where it could.
fn lava(happening: &Happening) -> String {
    let Some(first) = happening.struck.first() else {
        return "The ground opened and found nobody at work. It closed again.".into();
    };
    let row = ROWS[usize::from(first.row())];
    let plots = spelled(happening.struck.len() as u32);
    format!("Lava covers {plots} plots in the {row} row. They make nothing, and will be Hills.")
}

/// What an open gate comes to, which is nothing with too few humans at work.
fn gate(play: &Play) -> String {
    let plots = &play.view().colony.plots;
    let at_work = plots.iter().filter(|plot| plot.human.is_some()).count();
    let who = match play.rules().uprising.leavers(at_work) {
        0 => "Nobody has noticed.",
        _ => "Some of the humans at work have noticed.",
    };
    format!("The guard slept, and the gate is open. {who}")
}

/// What a sandstorm did to this many plots.
fn sand(plots: usize) -> String {
    let (plots, whose) = match plots {
        0 => {
            return "A sandstorm came for whoever was at work. Nobody was. It has left sand."
                .into();
        }
        1 => ("a plot".into(), "Its human needs"),
        _ => (
            format!("{} plots", spelled(plots as u32)),
            "Their humans need",
        ),
    };
    format!("A sandstorm has buried {plots}. {whose} fetching, and a new outfit.")
}

/// The map's rows, from the top.
const ROWS: [&str; 5] = ["top", "second", "middle", "fourth", "bottom"];

/// What the union wants from a trader with this many humans at work.
fn dues(humans: usize, each: u16) -> String {
    let yours = match humans {
        0 => "You have none at work, and get a leaflet.".into(),
        _ => format!("You have {humans} at work."),
    };
    format!("The humans have a union. Dues are {each} each. {yours}")
}

/// What a Void reads when something bad was due.
const SPARED: &str = "Something was about to happen to you. It could not find you.";

/// This client's turn while its clock waits, if there is something for them to read
/// before it.
pub(in crate::game) fn befell(play: &Play) -> Option<&Turn> {
    let turn = play.view().phase.turn()?;
    let is_yours = turn.seat == SEAT && matches!(turn.clock, Clock::Waiting(_));
    (is_yours && turn.has_news()).then_some(turn)
}

/// Whether nothing on the card took anything from its trader.
pub(in crate::game) fn is_good_news(turn: &Turn) -> bool {
    turn.incident.is_none_or(|incident| incident.gain.is_good())
}

/// The card for what this client's trader has to read before their turn, or nothing.
pub(in crate::game) fn card(play: &Play) -> Vec<Said> {
    let Some(turn) = befell(play) else {
        return Vec::new();
    };
    let mut lines = Vec::new();
    if let Some(unrest) = turn.mind {
        let mind = play.view().colony.edge(SEAT, play.rules()).mind;
        let more = mind.map_or(0, |mind| mind.turn.saturating_sub(100));
        lines.push(Said::new(
            format!("The brain cell is yours. You have {more}% more time."),
            true,
        ));
        lines.push(Said::new(format!("Unrest stands at {unrest}."), false));
    }
    if turn.was_spared {
        lines.push(Said::new(SPARED, true));
    }
    lines.extend(turn.incident.into_iter().flat_map(card_lines));
    lines
}

/// What happened, and what it comes to.
fn card_lines(Incident { cause, gain }: Incident) -> [Said; 2] {
    [
        Said::new(what_befell(cause), true),
        Said::new(settled(gain), false),
    ]
}

const fn what_befell(cause: Cause) -> &'static str {
    match cause {
        Cause::Claim => "An ancestor's shipping claim has been settled in your favour.",
        Cause::Audit => "The auditor found you asleep on the accounts, and did not like to ask.",
        Cause::Stare => "You stared at a clerk until they paid.",
        Cause::Crate => "You sat in a crate. By lunchtime it was addressed to you.",
        Cause::Sunbeam => "You slept in the sun, and were taken for a solar panel.",
        Cause::Tin => "Somebody opened a tin two decks away. You were first.",
        Cause::Follower => "A human has followed you home. It brought its own hat.",
        Cause::Satellite => "You nudged a satellite off its orbit. It was right there.",
        Cause::Vase => "A vase stood near the edge of a shelf. It no longer does.",
        Cause::Airlock => {
            "You asked for the airlock to be opened, and then did not go through. Fourteen times."
        }
        Cause::Console => "You sat on the navigation console. Nobody will discuss it.",
        Cause::Gallop => {
            "You ran the length of the station at three in the morning. There were witnesses."
        }
        Cause::Tasting => "You tasted the Rations, to be sure. All of them.",
        Cause::Converter => "You slept on the converter because it was warm. It has stopped.",
    }
}

fn settled(gain: Gain) -> String {
    match gain {
        Gain::Credits(credits) if credits < 0 => format!("You pay {}.", credits.unsigned_abs()),
        Gain::Credits(credits) => format!("You collect {credits}."),
        Gain::Goods(good, units) if units < 0 => {
            format!("You lose {}.", some(good, -i32::from(units)))
        }
        Gain::Goods(good, units) => format!("You gain {}.", some(good, units.into())),
        Gain::Human(job) => format!("It is equipped for {}.", job.name()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::layout::{LARGE, MINIMUM, screen_layout};
    use crate::game::overlay::beside;
    use crate::game::portrait::SIDE;
    use crate::sim::Rules;

    #[test]
    fn every_incident_says_what_happened_and_what_it_comes_to() {
        let rules = Rules::standard().incidents;
        let mut said: Vec<_> = rules
            .good
            .into_iter()
            .chain(rules.bad)
            .map(card_lines)
            .collect();
        assert_eq!(said[0][1].text, "You collect 75.");
        assert_eq!(said[3][1].text, "You gain 2 Alloy.");
        assert_eq!(said[6][1].text, "It is equipped for Rations.");
        assert_eq!(said[7][1].text, "You pay 50.");
        assert_eq!(said[12][1].text, "You lose 2 Rations.");
        said.sort_by(|one, other| one[0].text.cmp(&other[0].text));
        said.dedup_by_key(|lines| lines[0].text.clone());
        assert_eq!(said.len(), 14);
    }

    #[test]
    fn everything_a_box_can_say_fits_beside_the_face() {
        let incidents = Rules::standard().incidents;
        let all = incidents.good.into_iter().chain(incidents.bad);
        let mut all: Vec<Vec<_>> = all.map(|it| card_lines(it).to_vec()).collect();
        all.push(vec![Said::new(SPARED, true)]);
        for (columns, rows) in [MINIMUM, LARGE] {
            let layout = screen_layout(columns, rows).unwrap();
            for news in &all {
                let mind = [
                    "The brain cell is yours. You have 50% more time.",
                    "Unrest stands at 100.",
                ];
                let mut said = mind.map(|text| Said::new(text, true)).to_vec();
                said.extend(news.iter().cloned());
                let rows = beside::rows(&said, &layout);
                let lines = beside::lines(&said);
                let words = lines.len();
                assert!(2 * words <= SIDE - 8, "{news:?}: {words} lines");
                let gaps = lines.iter().filter(|it| it.spans.is_empty());
                assert_eq!(gaps.count(), said.len() - 1);
                // A letter's row of clear inside all round.
                let height = rows.len();
                for (at, row) in rows.iter().enumerate() {
                    let text = row.trim_matches('d').trim_matches('k');
                    let is_edge = !(6..height - 6).contains(&at);
                    assert!(!is_edge || text.is_empty(), "{news:?}: row {at}");
                    assert!(row.len() == rows[0].len() && !row.ends_with("bd"));
                }
            }
        }
    }
}
