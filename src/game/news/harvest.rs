//! The bottom line's words for what the plots made.

use super::super::play::SEAT;
use super::super::words::{listed, some, version};
use crate::sim::{Good, View};

/// What it says while units come up, which is the same for everybody.
const COMING: [&str; 3] = [
    "The plots hand over what they made.",
    "The harvest is in. The humans wave it goodbye.",
    "The harvest is in. It is counted, and then counted by someone else.",
];

/// What comes after the sum of one's own, in the same rounds. Short, as the sum can take
/// one and a half of a large window's two rows.
const SUMMED: [&str; 3] = ["The humans wave.", "It adds up.", "Nobody claps."];

/// The bottom line of the harvest: what this client's plots made, once all of it shows.
pub(in crate::game) fn harvest(view: &View) -> String {
    let (colony, round) = (&view.colony, view.colony.round as usize);
    if view.phase.left_to_read().is_none() {
        return version(COMING, round).into();
    }
    let made = |good: &Good| {
        let plots = colony.plots.iter();
        let ours = plots.filter(|plot| plot.owner == Some(SEAT) && plot.job() == Some(*good));
        let units: i32 = ours.map(|plot| i32::from(plot.produced)).sum();
        (units > 0).then(|| some(*good, units))
    };
    let goods: Vec<_> = Good::ALL.iter().filter_map(made).collect();
    if !goods.is_empty() {
        let rest = version(SUMMED, round);
        format!("Your plots made {}. {rest}", listed(&goods))
    } else if colony.jobs(SEAT).next().is_some() {
        "Your plots made nothing. The humans call it a slow day.".into()
    } else {
        "You have nobody at work. The land did what land does.".into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::letters::wrapped;
    use crate::game::play::Play;
    use crate::sim::{Cat, Phase, Production, Rules, SeatId, Worker};

    /// A colony whose harvest has shown, with these plots at work and what they made.
    fn reaped(round: u32, plots: &[(SeatId, Good, u8)]) -> View {
        let mut view = Play::new(Rules::standard(), 7, Cat::default())
            .view()
            .clone();
        view.phase = Phase::Production(Production {
            shown: 9,
            left: 1,
            reading: Some(1),
        });
        view.colony.round = round;
        for (plot, (seat, good, units)) in view.colony.plots.iter_mut().zip(plots) {
            plot.owner = Some(*seat);
            plot.human = Some(Worker::new(*good));
            plot.produced = *units;
        }
        view
    }

    #[test]
    fn it_adds_up_what_one_s_own_plots_made_of_each_good() {
        let plots = [
            (SEAT, Good::Power, 3),
            (SEAT, Good::Rations, 1),
            (SeatId(1), Good::Alloy, 5),
            (SEAT, Good::Power, 4),
            (SEAT, Good::Nepeta, 0),
        ];
        let told = |round, plots: &[_]| harvest(&reaped(round, plots));
        let sum = "Your plots made 1 Ration and 7 Power.";
        assert_eq!(told(3, &plots), format!("{sum} {}", SUMMED[0]));
        assert_eq!(told(4, &plots), format!("{sum} {}", SUMMED[1]));
        assert!(told(4, &plots[1..2]).starts_with("Your plots made 1 Ration. "));
        let all = Good::ALL.map(|good| (SEAT, good, 2));
        let sum = "Your plots made 2 Rations, 2 Power, 2 Alloy and 2 Nepeta.";
        assert!(told(4, &all).starts_with(sum));
        assert!(told(4, &plots[4..]).starts_with("Your plots made nothing."));
        assert!(told(4, &plots[2..3]).starts_with("You have nobody at work."));
    }

    #[test]
    fn it_does_not_say_the_same_twice_in_a_round_and_fits_two_rows_of_a_large_window() {
        let most = Good::ALL.map(|good| (SEAT, good, 28));
        for round in 1..=3 {
            let mut view = reaped(round, &most);
            let sum = harvest(&view);
            assert!(wrapped(&sum, 288).len() <= 2, "{sum}");
            view.phase = Phase::Production(Production {
                shown: 0,
                left: 1,
                reading: None,
            });
            assert!(!harvest(&view).contains(SUMMED[round as usize % 3]));
        }
    }
}
