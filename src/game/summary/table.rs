//! Who has what on the summary, line by line, and what the bottom line makes of
//! it.

use super::Title;
use crate::game::play::{Play, SEAT, name};
use crate::game::portrait::Who;
use crate::game::title::NAME;
use crate::game::words::{called, version};
use crate::sim::{Cat, Crowd, Phase, SEATS, SeatId, View};

/// One row of the summary: whose it is, and the humans' if it is no trader's.
#[derive(Debug, Clone)]
pub(super) struct Row {
    pub seat: Option<SeatId>,
    /// What they have, line by line, and at last what it comes to.
    pub lines: Vec<(String, String)>,
    total: i32,
}

impl Row {
    /// The row of `seat`, of these parts, whose last line goes by `total`.
    fn new(seat: Option<SeatId>, parts: Vec<(String, i32)>, total: String) -> Self {
        let sum = parts.iter().map(|(_, credits)| credits).sum();
        let lines = parts.into_iter().chain([(total, sum)]);
        Self {
            seat,
            lines: lines.map(|(label, it)| (label, it.to_string())).collect(),
            total: sum,
        }
    }

    /// What a trader has, or what they came to on each world once that is added up. On the
    /// last summary, which is official, they have the humans by their name on paper. On a
    /// server the person who plays them may have a name.
    fn trader(seat: SeatId, play: &Play) -> Self {
        let (view, at) = (play.view(), usize::from(seat.0));
        let parts = if adds_up(view) {
            let done = view.journey.done.iter();
            done.map(|it| (it.world.name().to_uppercase(), it.standings[at]))
                .collect()
        } else {
            let worth = view.colony.worth(seat, &play.rules().standings);
            let is_over = view.phase == Phase::Over;
            let humans = if is_over { NAME } else { "HUMANS" };
            vec![
                ("MONEY".into(), worth.credits),
                ("LAND".into(), worth.land),
                ("GOODS".into(), worth.goods),
                (humans.into(), worth.humans),
            ]
        };
        let total = format!("{} TOTAL", play.names()[at]);
        Self::new(Some(seat), parts, total.trim_start().into())
    }

    fn humans(crowd: Crowd) -> Self {
        let Crowd {
            escaped,
            taken,
            worth,
        } = crowd;
        let parts = vec![
            (format!("{escaped} GOT AWAY"), worth.humans),
            (format!("{taken} GOODS TAKEN"), worth.goods),
        ];
        Self::new(None, parts, "TOTAL".into())
    }
}

/// Whether it is time to add up what everybody came to on each world of a campaign:
/// between two of them, and at the end.
pub(super) fn adds_up(view: &View) -> bool {
    let done = view.journey.done.len();
    (view.colony.round == 0 && done > 0) || (view.phase == Phase::Over && done > 1)
}

/// Everyone, whoever has the most first: here, or on all worlds together when those are
/// added up.
pub(in crate::game) fn ranking(view: &View) -> [SeatId; SEATS] {
    if adds_up(view) {
        view.leaders()
    } else {
        view.colony.ranking()
    }
}

/// Whose each row is, the first of them first. The humans have one once it is their
/// moment.
fn order(play: &Play) -> Vec<Option<SeatId>> {
    let mut order = ranking(play.view()).map(Some).to_vec();
    if let Some(crowd) = play.humans() {
        order.insert(crowd.place(play.view().journey.totals()), None);
    }
    order
}

/// Whoever this seat is, of traders who play `cats`, or a human for no seat.
pub(super) fn who(seat: Option<SeatId>, cats: [Cat; SEATS]) -> Who {
    seat.map_or(Who::Human, |seat| Who::Cat(cats[usize::from(seat.0)]))
}

/// Who is first on the summary that is up.
pub(super) fn first(play: &Play) -> Who {
    who(order(play)[0], play.view().colony.cats)
}

/// Every row, from the top.
pub(super) fn table(play: &Play) -> Vec<Row> {
    let row = |seat: Option<SeatId>| match seat {
        Some(seat) => Row::trader(seat, play),
        None => Row::humans(play.humans().unwrap_or_default()),
    };
    order(play).into_iter().map(row).collect()
}

/// What the traders have together.
pub(super) fn colony(table: &[Row]) -> i32 {
    let traders = table.iter().filter(|row| row.seat.is_some());
    traders.map(|row| row.total).sum()
}

/// What comes after who owns the most, when that is you and when it is a rival.
const AHEAD: [&str; 3] = [
    "The others have noticed.",
    "Someone has asked to see your books.",
    "You may mention it once.",
];
const BEHIND: [&str; 3] = [
    ", and would rather not discuss it.",
    ", and has brought a chart.",
    ". It was counted again, at your request.",
];

/// The bottom line, and whom it is about: who is first.
pub(in crate::game) fn message(play: &Play) -> (SeatId, String) {
    let view = play.view();
    let title = super::title(view);
    if title == Some(Title::BeforeTheFirst) {
        let text = "Four traders, one colony. The humans have not been consulted.";
        return (SEAT, text.into());
    }
    let first = ranking(view)[0];
    let round = view.colony.round as usize;
    let text = match (view.journey.next, first) {
        (Some(next), _) => format!(
            "{} did best here. Nothing of it comes along. Next is {}.",
            name(first, view),
            called(next)
        ),
        _ if title == Some(Title::Campaign) => lead(view),
        (_, SEAT) => format!("You own the most. {}", version(AHEAD, round)),
        (_, rival) => format!(
            "{} owns the most{}",
            name(rival, view),
            version(BEHIND, round)
        ),
    };
    (first, text)
}

/// Who leads a campaign, and by how much.
fn lead(view: &View) -> String {
    let (totals, [first, second, ..]) = (view.journey.totals(), view.leaders());
    let ahead = |seat: SeatId| totals[usize::from(seat.0)];
    let by = ahead(first) - ahead(second);
    let next = called(view.colony.world);
    match first {
        _ if by == 0 => format!("Next is {next}. Nobody is ahead, and each has a theory why."),
        SEAT => {
            format!("Next is {next}. You are ahead by {by}, which the others have worked out.")
        }
        rival => {
            let rival = name(rival, view);
            format!("Next is {next}. {rival} is ahead by {by}, which you have worked out.")
        }
    }
}

/// What becomes of the colony, for each of its grades, and of those of a campaign.
const VERDICTS: [&str; 4] = [
    "The colony is ruined. It will be described as a learning experience.",
    "The colony got by. A short report has been filed.",
    "The colony did well. The cats have shared out the credit.",
    "The colony is rich. The cats always knew they would be.",
];
const VERDICTS_ON_ALL: [&str; 4] = [
    "The colonies are ruined. Each report blames the other ones.",
    "The colonies got by. Their reports have been stapled together.",
    "The colonies did well. The cats would like to see some more.",
    "The colonies are rich. The cats have stopped counting them.",
];

/// The bottom line when the game is over, and whom it is about: the winner, and
/// you if that is the humans. Once they have their row, it says what the colony
/// comes to, as that has made room for them.
pub(in crate::game) fn verdict(play: &Play) -> (SeatId, String) {
    let (view, order) = (play.view(), order(play));
    let total: i32 = view.journey.totals().iter().sum();
    let (all, verdicts) = if adds_up(view) {
        ("colonies come", VERDICTS_ON_ALL)
    } else {
        ("colony comes", VERDICTS)
    };
    let (winner, wins) = match order[0] {
        None => {
            let text = format!("The humans win. They have bought your ship. The {all} to {total}.");
            return (SEAT, text);
        }
        Some(SEAT) => (SEAT, "You win.".into()),
        Some(rival) => (rival, format!("{} wins.", name(rival, view))),
    };
    let rest = if order.len() > SEATS {
        format!("The {all} to {total}. The humans have kept score too.")
    } else {
        let each = total / view.journey.done.len().max(1) as i32;
        verdicts[play.rules().standings.grade(each)].into()
    };
    (winner, format!("{wins} {rest}"))
}
