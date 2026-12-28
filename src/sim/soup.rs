//! Soup: while the humans whisper, a trader's Nepeta goes into it as a round opens, a
//! unit for each of their humans who didn't work late. Whoever had some neither plots by
//! themselves in that round nor leaves when the others rise.

use super::colony::{Colony, Good, Plotting, Worker};
use super::event::Event;
use super::rules::Rules;
use super::unrest::Mood;
use super::{SeatId, Secrets};

impl Colony {
    /// Units of Nepeta that the humans of `seat` take as the next round opens: none if
    /// all is calm, or if there is no next one.
    #[must_use]
    pub fn soup(&self, seat: SeatId, rules: &Rules) -> i32 {
        let is_served = self.mood > Mood::Calm && self.round < rules.rounds;
        let eaters = self.humans(seat).filter(Worker::is_in_time_for_soup);
        i32::from(is_served) * eaters.count() as i32
    }
}

impl Worker {
    /// Whether they are back for soup, which they are unless they worked late.
    #[must_use]
    pub const fn is_in_time_for_soup(&self) -> bool {
        !self.is_overworked
    }
}

/// Serves everyone's humans as far as their trader's Nepeta goes: whoever plots first,
/// and then in the order of their plots. What the last round's did for them is over.
pub(in crate::sim) fn serve(
    (colony, secrets): (&mut Colony, &mut Secrets),
    rules: &Rules,
    events: &mut Vec<Event>,
) {
    for human in colony.humans_mut() {
        human.had_soup = false;
    }
    for seat in SeatId::ALL {
        let stock = colony.holding(seat).stock[Good::Nepeta as usize];
        let units = colony.soup(seat, rules).min(stock);
        if units <= 0 {
            continue;
        }
        colony.holding_mut(seat).stock[Good::Nepeta as usize] -= units;
        let theirs = colony.plots.iter_mut();
        let theirs = theirs.filter(|plot| plot.owner == Some(seat));
        let theirs = theirs.filter_map(|plot| plot.human.as_mut());
        let mut theirs: Vec<&mut Worker> = theirs.filter(|it| it.is_in_time_for_soup()).collect();
        // The sort keeps equals in the order of their plots.
        theirs.sort_by_key(|human| human.plotting == Plotting::No);
        for human in theirs.into_iter().take(units as usize) {
            (human.plotting, human.had_soup) = (Plotting::No, true);
        }
        secrets.stir(-units * i32::from(rules.unrest.soup));
        events.push(Event::Fed { seat, units });
    }
}
