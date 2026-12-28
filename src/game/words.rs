//! What the lines above and below the world view say: the phase, what there
//! is to do, and the news. They name no key: those are in the manual.

use super::auction;
use super::land::{land, seen};
use super::look::Look;
use super::manual;
use super::news::{News, RISEN, harvest, headline, refused, told, what_happened};
use super::online;
use super::pause::Open;
use super::play::{Play, SEAT, name};
use super::summary;
use crate::sim::{
    Clock, Deed, Doors, Good, Hands, LandRush, Lot, Phase, Place, Plot, PlotId, Refusal, Room,
    SeatId, Turn, Uprising, UprisingStage, View, WorldId,
};

/// The plot under the cat whose turn it is, if it is outside.
fn standing_on(view: &View) -> Option<PlotId> {
    match &view.phase {
        Phase::Turn(turn) => turn.plot(),
        _ => None,
    }
}

fn is_paused(play: &Play, open: Open) -> bool {
    matches!(open, Open::Pause(_)) && open.holds(play)
}

/// Whose turn or hunt it is, unless the game is paused: the phase is in their colour.
pub(in crate::game) fn acting(play: &Play, open: Open) -> Option<SeatId> {
    play.acting().filter(|_| !is_paused(play, open))
}

/// What the middle of the top line calls the phase.
pub(in crate::game) fn phase(play: &Play, open: Open) -> String {
    let view = play.view();
    let part = match &view.phase {
        _ if is_paused(play, open) => return "PAUSED".into(),
        Phase::Arrival(_) => return "ARRIVAL".into(),
        Phase::Departure(_) => return "DEPARTURE".into(),
        Phase::Standings { .. } => return "SUMMARY".into(),
        Phase::Over => return "GAME OVER".into(),
        Phase::LandRush(_) => "LAND RUSH".into(),
        Phase::Turn(turn) if turn.seat == SEAT => "YOUR TURN".into(),
        Phase::Turn(turn) => format!("{}'S TURN", name(turn.seat, view).to_uppercase()),
        Phase::Uprising(_) => "RESTRUCTURING".into(),
        Phase::Happening { .. } => {
            let happening = view.colony.happening.as_ref();
            happening.map_or("", |it| headline(it.event)).into()
        }
        Phase::Production(_) => "PRODUCTION".into(),
        Phase::Auction(market) => match market.lot {
            Lot::Good(good) => {
                let good = good.name().to_uppercase();
                format!("{good}, PRICE {}", market.price)
            }
            Lot::Plot(_) => "LAND SALE".into(),
        },
    };
    let world = if play.rules().worlds > 1 {
        format!("WORLD {}, ", view.journey.nth())
    } else {
        String::new()
    };
    let (round, rounds) = (view.colony.round, play.rules().rounds);
    format!("{world}ROUND {round} OF {rounds}: {part}")
}

/// A count in words, as far as twelve.
pub(in crate::game) fn spelled(count: u32) -> String {
    const WORDS: [&str; 13] = [
        "no", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
        "eleven", "twelve",
    ];
    WORDS
        .get(count as usize)
        .map_or_else(|| count.to_string(), |word| (*word).into())
}

/// So many units of a good.
pub(in crate::game) fn some(good: Good, units: i32) -> String {
    match (good, units) {
        (Good::Rations, 1) => "1 Ration".into(),
        _ => format!("{units} {}", good.name()),
    }
}

/// Several things as one reads them.
pub(in crate::game) fn listed(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [others @ .., last] => format!("{} and {last}", others.join(", ")),
    }
}

/// One of the versions of a line that comes back again and again, so it is not the
/// same each time. `at` is whatever goes up by one from one time to the next.
pub(in crate::game) const fn version(lines: [&'static str; 3], at: usize) -> &'static str {
    lines[at % lines.len()]
}

/// What this client's trader has, for the top line.
pub(in crate::game) fn purse(play: &Play) -> String {
    let holding = play.view().colony.holding(SEAT);
    let goods = play.rules().goods().zip(holding.stock);
    goods
        .map(|(good, units)| format!("  {} {units}", good.name()))
        .fold(format!("{} credits", holding.credits), |all, one| {
            all + &one
        })
}

/// The bottom line and whose colour it is in: the plot being looked at, then
/// news while it is new, and otherwise what there is to do. The pause box's says when
/// the game can't be kept.
pub(in crate::game) fn message(
    play: &Play,
    news: &News,
    look: &Look,
    open: Open,
    is_kept: bool,
) -> (SeatId, String) {
    let view = play.view();
    match open {
        Open::Manual { page, .. } => return (SEAT, manual::footer(page).into()),
        Open::Pause(_) => return (SEAT, paused(play, is_kept)),
        // The other two open only before a game.
        Open::Settings(_) | Open::Online(_) | Open::Nothing => {}
    }
    if let Some(text) = play.trouble() {
        return (SEAT, text);
    }
    if let Some(plot) = look.plot() {
        return seen(plot, play);
    }
    if let Some((seat, text)) = news.now(view) {
        return (seat, text.into());
    }
    if let Some(text) = online::awaited(play) {
        return (SEAT, text);
    }
    let speaker = play.acting().unwrap_or(SEAT);
    let text = match &view.phase {
        Phase::Arrival(_) => landing(view.colony.world).into(),
        Phase::Departure(_) if let Some(next) = view.journey.next => format!(
            "The ship leaves for {}. The humans have been told that it returns.",
            called(next)
        ),
        Phase::Departure(_) => format!(
            "The ship returns in {} rounds. The colony belongs to whoever sits on it.",
            spelled(play.rules().rounds)
        ),
        Phase::Standings { .. } => return summary::message(play),
        Phase::LandRush(rush) => claiming(rush, play),
        Phase::Turn(turn) if turn.seat == SEAT => prompt(turn, play),
        Phase::Turn(turn) => watching(turn, view),
        Phase::Uprising(uprising) => hunting(uprising, view),
        Phase::Happening { .. } => {
            let happening = view.colony.happening.as_ref();
            happening.map_or_else(String::new, |it| what_happened(it, play))
        }
        Phase::Production(_) => harvest(view),
        Phase::Over => return summary::verdict(play),
        Phase::Auction(market) => match (play.for_sale(), market.lot) {
            (Some(plot), _) => {
                let land = land(plot, play);
                format!("For sale: {land} Bids start at {}.", market.price)
            }
            (None, Lot::Plot(_)) => return auction::bidding(market, view),
            (None, Lot::Good(_)) => auction::message(market, view),
        },
    };
    (speaker, text)
}

/// What the pause box's line says, with the code that leads others to a game on a server,
/// if it does.
fn paused(play: &Play, is_kept: bool) -> String {
    let text = if play.is_far() {
        "The colony goes on without you. Do not take long."
    } else if is_kept {
        "The game waits for you. The others pretend not to mind."
    } else {
        "This game can't be kept here. Leave the program, and it is gone."
    };
    let code = play.code().filter(|_| !play.is_open());
    let code = code.map(|code| format!(" The code is {code}."));
    text.to_owned() + &code.unwrap_or_default()
}

fn claiming(rush: &LandRush, play: &Play) -> String {
    let seat = usize::from(SEAT.0);
    if rush.has_plot[seat] {
        return "You have your plot. The others are still looking.".into();
    }
    if rush.claims[seat].is_some() {
        return "Your claim is in. Someone is checking it.".into();
    }
    let id = rush.cursors[seat];
    let (plot, land) = (play.view().colony.plot(id), land(id, play));
    if plot.is_free() {
        format!("{land} It is free to claim.")
    } else if plot.terrain.is_none() {
        "Move your box to a free plot, and claim it.".into()
    } else {
        format!("{land} It is taken.")
    }
}

/// What to say on this client's own turn. In the Depot that includes how many
/// humans there are, as it can have more than it has stalls.
fn prompt(turn: &Turn, play: &Play) -> String {
    let offer = offer(turn, play);
    match turn.place {
        Place::Port(at) if Room::at(at) == Some(Room::Depot) => {
            format!("{offer} Humans waiting: {}.", play.view().colony.depot)
        }
        Place::Port(at) if Room::at(at) == Some(Room::Informant) => {
            play.view().tip.map_or(offer, |tip| told(tip).into())
        }
        _ => offer,
    }
}

/// What there is to do here.
fn offer(turn: &Turn, play: &Play) -> String {
    let rules = &play.rules().turn;
    if matches!(turn.clock, Clock::Waiting(_)) {
        return "Your turn. The clock starts when you do.".into();
    }
    match turn.offer {
        Ok(Deed::Buy) => format!(
            "Humans, {} each. They come with nothing.",
            play.view().colony.human_price
        ),
        Ok(Deed::Equip(job)) => match turn.outfit_price(&play.view().colony, play.rules()) {
            0 => format!(
                "Outfits for {}. Yours is free, as it had another.",
                job.name()
            ),
            price => format!(
                "Outfits for {}, {price} each. Your human is measured.",
                job.name()
            ),
        },
        Ok(Deed::Upgrade) => format!(
            "The Vet improves your human for {} Alloy.",
            rules.next_visit(turn.hands.upgrades()).unwrap_or(0)
        ),
        Ok(Deed::Survey) => format!("A survey of one plot, {}.", rules.survey_price),
        Ok(Deed::Ask) => format!(
            "A word on how the humans are, {}. No receipt.",
            rules.tip_price
        ),
        Ok(Deed::Drink) => "The Milk Bar ends your turn. It pays more the sooner you come.".into(),
        Ok(Deed::Place) => "Your plot. Your human could work here.".into(),
        Ok(Deed::PickUp) => pick_up(play.view()).into(),
        Ok(Deed::Read) => "The survey kit is ready for this plot.".into(),
        // They have keys of their own.
        Ok(Deed::Overwork | Deed::Inspect { .. } | Deed::Incite) => String::new(),
        Err(Refusal::Nothing) => hint(turn, play),
        Err(Refusal::NotYours) => "Your own plots have your colour round them.".into(),
        Err(refusal) => refused(refusal).unwrap_or_default().into(),
    }
}

/// What the human on the plot under the cat is doing.
fn pick_up(view: &View) -> &'static str {
    let plot = standing_on(view).map(|plot| view.colony.plot(plot));
    if plot.is_some_and(Plot::is_buried) {
        "Your human is under the sand here. It could be dug out."
    } else if plot.is_some_and(Plot::is_overworked) {
        "Your human works late here. It could still come along."
    } else {
        "Your human works here. It could come along."
    }
}

/// A world's name as it is in a sentence.
pub(in crate::game) const fn called(world: WorldId) -> &'static str {
    match world {
        WorldId::Temperate => "Temperate",
        WorldId::Desert => "the Desert",
        WorldId::PenalColony => "the Penal colony",
        WorldId::Jungle => "the Jungle",
        WorldId::Volcanic => "Volcanic",
        WorldId::IceMoon => "the Ice moon",
        WorldId::AsteroidBelt => "the Asteroid belt",
    }
}

/// What is said as the ship comes down.
const fn landing(world: WorldId) -> &'static str {
    match world {
        WorldId::Temperate => "Landing on Temperate. The humans have been informed.",
        WorldId::Desert => "Landing in the Desert. There is sand in the engine already.",
        WorldId::PenalColony => {
            "Landing at the Penal colony. Two counts of the humans gave two numbers."
        }
        WorldId::Jungle => "Landing in the Jungle. Something is already growing on the ship.",
        WorldId::Volcanic => {
            "Landing on Volcanic. The ground is warm. The cats have lain down on it."
        }
        WorldId::IceMoon => "Landing on the Ice moon. The humans have been given a blanket.",
        WorldId::AsteroidBelt => "Landing in the Asteroid belt. Please hold on to your plot.",
    }
}

/// Which way is out of the base.
fn way_out(port: PlotId) -> &'static str {
    let doors = Doors::of(port);
    match (doors.west, doors.east) {
        (true, false) => "The left end of the corridor leads outside",
        (false, true) => "The right end of the corridor leads outside",
        _ => "Both ends of the corridor lead outside",
    }
}

/// Where to go from a place with nothing to do.
fn hint(turn: &Turn, play: &Play) -> String {
    let view = play.view();
    if let Some(plot) = standing_on(view) {
        let way_back = "The base is the way back in.";
        return format!("{} {way_back}", land(plot, play));
    }
    let way_out = way_out(view.colony.port);
    match turn.hands {
        Hands::Empty => format!("The Depot sells humans. {way_out}."),
        Hands::Human { job: None, .. } => {
            let rooms = spelled(play.rules().goods().count() as u32);
            format!("Your human needs an outfit. The {rooms} rooms above sell them.")
        }
        Hands::Human { .. } => format!("{way_out}, to your plots."),
        Hands::Survey => format!("{way_out}. Any plot will do."),
    }
}

/// What goes on in an uprising.
fn hunting(uprising: &Uprising, view: &View) -> String {
    match uprising.stage {
        UprisingStage::Outbreak(_) => RISEN.into(),
        UprisingStage::Hunt(hunt) => {
            let left = uprising.quarry(hunt.seat).count() as u32;
            let (count, plural) = (spelled(left), if left == 1 { "" } else { "s" });
            match (hunt.seat, hunt.clock) {
                (SEAT, Clock::Waiting(_)) => {
                    format!("Bring back {count} human{plural}. The clock starts when you do.")
                }
                (SEAT, Clock::Running(_)) => {
                    format!("Catch {count} human{plural} before they are off the map.")
                }
                (rival, _) => {
                    let who = name(rival, view);
                    format!("{who} is after {count} human{plural}, on all fours. Look away.")
                }
            }
        }
        UprisingStage::Dust(_) => "The cats stand up. Nobody mentions it.".into(),
        UprisingStage::Report { .. } => "The report is in. It uses the word 'orderly'.".into(),
    }
}

/// What a rival is doing.
fn watching(turn: &Turn, view: &View) -> String {
    let who = name(turn.seat, view);
    match (turn.place, turn.hands) {
        (Place::Port(_), Hands::Empty) => format!("{who} looks into the rooms."),
        (Place::Port(_), _) => format!("{who} is shopping."),
        (Place::Map(_), Hands::Human { .. }) => format!("{who} walks a human to work."),
        (Place::Map(_), _) => format!("{who} is out on the map."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::{Cat, Rules};

    #[test]
    fn what_every_round_says_goes_by_the_round() {
        let mut play = Play::new(Rules::standard(), 7, Cat::default());
        let mut said = |phase: &Phase, leader: SeatId, round| {
            play.stage(|view| {
                view.phase = phase.clone();
                view.colony.round = round;
                for seat in SeatId::ALL {
                    let standing = i32::from(seat == leader);
                    view.colony.holdings[usize::from(seat.0)].standing = standing;
                }
            });
            let (news, look) = (News::default(), Look::default());
            message(&play, &news, &look, Open::Nothing, true).1
        };
        let standings = Phase::Standings { left: 1 };
        for round in 1..=4 {
            let at = round as usize % 3;
            let yours = [
                "You own the most. The others have noticed.",
                "You own the most. Someone has asked to see your books.",
                "You own the most. You may mention it once.",
            ];
            assert_eq!(said(&standings, SEAT, round), yours[at]);
            let theirs = [
                "Blue owns the most, and would rather not discuss it.",
                "Blue owns the most, and has brought a chart.",
                "Blue owns the most. It was counted again, at your request.",
            ];
            assert_eq!(said(&standings, SeatId(1), round), theirs[at]);
        }
    }
}
