//! What the game knows and the traders don't. Nothing here is part of a view
//! unless a trader found it out.

use super::beacon::Salvage;
use super::colony::{PLOTS, Plot, PlotId};
use super::crowd::Loot;
use super::dice::Dice;
use super::happening::ColonyEvent;
use super::incident::Incidents;
use super::rules::UprisingRules;
use super::uprising::Odds;
use super::{SEATS, SeatId};

/// The game's secrets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::sim) struct Secrets {
    /// How rich each plot is in Nepeta.
    pub richness: Vec<u8>,
    /// Which plots each trader has surveyed.
    surveyed: [[bool; PLOTS]; SEATS],
    /// What the Informant told each trader this round.
    tips: [Option<Odds>; SEATS],
    /// How much the humans mind, in hundredths of a point. Never below 0.
    pub unrest: i32,
    /// What each plot made this round, before it has shown.
    pub harvest: Vec<u8>,
    /// What the humans have got away with here so far.
    pub loot: Loot,
    /// The colony's events still to come, the next one last.
    pub deck: Vec<ColonyEvent>,
    /// The traders' own events still to come.
    pub incidents: Incidents,
    /// The beacon still to light up this round.
    pub salvage: Option<Salvage>,
    /// Who has the shared mind this round.
    pub mind: Option<SeatId>,
}

impl Secrets {
    pub fn new(
        richness: Vec<u8>,
        deck: Vec<ColonyEvent>,
        incidents: Incidents,
        unrest: i32,
    ) -> Self {
        Self {
            richness,
            surveyed: [[false; PLOTS]; SEATS],
            tips: [None; SEATS],
            unrest,
            harvest: Vec::new(),
            loot: Loot::default(),
            deck,
            incidents,
            salvage: None,
            mind: None,
        }
    }

    /// Moves a jailbreak that is due to the bottom of the deck, as the humans rise
    /// only once a round.
    pub fn put_off_jailbreak(&mut self) {
        if self.deck.last() == Some(&ColonyEvent::Jailbreak) {
            self.deck.rotate_right(1);
        }
    }

    pub const fn knows(&self, seat: SeatId, plot: PlotId) -> bool {
        self.surveyed[seat.0 as usize][plot.0 as usize]
    }

    pub const fn survey(&mut self, seat: SeatId, plot: PlotId) {
        self.surveyed[seat.0 as usize][plot.0 as usize] = true;
    }

    /// Lays open a plot that is this rich. Everyone knows of it.
    pub fn uncover(&mut self, plot: PlotId, richness: u8) {
        self.richness[usize::from(plot.0)] = richness;
        for seat in SeatId::ALL {
            self.survey(seat, plot);
        }
    }

    /// Swaps the Nepeta of this many pairs of plots. Nobody's survey of them holds
    /// any more.
    pub fn shake(&mut self, pairs: usize, port: PlotId, dice: &mut Dice) {
        let mut plots: Vec<_> = PlotId::all().filter(|plot| *plot != port).collect();
        dice.shuffle(&mut plots);
        let plots: Vec<_> = plots.iter().map(|plot| usize::from(plot.0)).collect();
        for &[one, other] in plots.as_chunks().0.iter().take(pairs) {
            self.richness.swap(one, other);
            for surveyed in &mut self.surveyed {
                (surveyed[one], surveyed[other]) = (false, false);
            }
        }
    }

    /// What the Informant told `seat` this round.
    pub fn tip(&self, seat: SeatId) -> Option<Odds> {
        self.tips.get(usize::from(seat.0)).copied().flatten()
    }

    /// Tells `seat` how likely an uprising is with the Unrest there is now.
    pub fn ask(&mut self, seat: SeatId, rules: &UprisingRules) {
        self.tips[usize::from(seat.0)] = Some(rules.odds(self.unrest));
    }

    /// What was told is old once a new round begins.
    pub const fn forget(&mut self) {
        self.tips = [None; SEATS];
    }

    /// Writes what `seat` has found out on its copy of the plots. A seat the
    /// game does not have has found out nothing.
    pub fn reveal(&self, seat: SeatId, plots: &mut [Plot]) {
        let Some(surveyed) = self.surveyed.get(usize::from(seat.0)) else {
            return;
        };
        for ((plot, richness), knows) in plots.iter_mut().zip(&self.richness).zip(surveyed) {
            plot.richness = knows.then_some(*richness);
        }
    }

    /// The most any plot made this round.
    pub fn most(&self) -> u8 {
        self.harvest.iter().copied().max().unwrap_or(0)
    }
}
