//! Land: what a plot and a human on it are worth to a bot, and racing for a
//! free plot.

use crate::sim::{
    Calms, Colony, Direction, Good, Input, LandRush, PlotId, Plotting, Rules, SeatId, View,
    Weights, Worker,
};

/// What a unit of each good counts for, and what one of Power fetches, in hundredths of
/// a credit.
#[derive(Debug, Clone, Copy)]
pub(in crate::bots) struct Values {
    pub goods: [i32; 4],
    pub power: i32,
}

/// A bot's eye for land: whose it is, and what it cares about.
pub(in crate::bots) struct Eye<'a> {
    pub seat: SeatId,
    pub colony: &'a Colony,
    pub rules: &'a Rules,
    pub weights: Weights,
    /// Whom it found incited on this turn. Where whispers don't carry it can't tell
    /// from afar, and would come back to them.
    pub stirred: &'a [PlotId],
}

impl Eye<'_> {
    /// Units a plot makes on a job, in tenths. Unsurveyed, its Nepeta is a hope
    /// while the plot isn't the bot's own, and nothing to count on once it is.
    fn output(&self, plot: PlotId, job: Good) -> i32 {
        let plot = self.colony.plot(plot);
        let rules = &self.rules.production;
        let made = rules.output(plot.terrain, job);
        // One that is nobody's yet is looked at as the bot's.
        let edge = self
            .colony
            .edge(plot.owner.unwrap_or(self.seat), self.rules);
        let grows = match made.or(plot.richness) {
            Some(units) => i32::from(units) * 10,
            None if plot.owner == Some(self.seat) => 0,
            None => self.rules.bots.hunch.into(),
        };
        grows + rules.extra(plot, job, edge) * 10
    }

    /// How many rounds come after this one.
    pub const fn rounds_left(&self) -> i32 {
        self.rules.rounds.saturating_sub(self.colony.round) as i32
    }

    /// What it expects a unit of each good to fetch, in credits: the market's
    /// next price, once every plot has made its share and everyone has eaten.
    fn outlook(&self) -> [i32; 4] {
        let mut left = self.colony.store;
        for plot in PlotId::all() {
            if let Some(job) = self.colony.plot(plot).makes() {
                left[job as usize] += self.output(plot, job) / 10;
            }
        }
        Good::ALL.map(|good| {
            let price = self.colony.prices[good as usize];
            let rules = self.rules.market.good(good);
            if rules.swing > 0 {
                return price;
            }
            let needs = self.colony.demands(good, self.rules);
            let supply = left[good as usize] + self.colony.in_hand(good) - needs;
            rules.price_after(price, needs, supply)
        })
    }

    /// What a unit of each good fetches, in hundredths of a credit.
    fn plain_values(&self) -> Values {
        let goods = self.outlook().map(|price| price * 100);
        let power = goods[Good::Power as usize];
        Values { goods, power }
    }

    /// What a unit of each good counts for, in hundredths of a credit: more for
    /// what the bot runs short of, and for what it already makes.
    pub fn values(&self) -> Values {
        let outlook = self.outlook();
        let goods = Good::ALL.map(|job| {
            let on_it = self
                .own()
                .filter(|plot| self.colony.plot(*plot).makes() == Some(job));
            let made: i32 = on_it.map(|plot| self.output(plot, job)).sum();
            let is_short = made < self.colony.need(self.seat, job, &self.rules.production) * 10;
            let share = 100
                + i32::from(is_short) * i32::from(self.weights.needs)
                + i32::from(made > 0) * i32::from(self.weights.focus);
            outlook[job as usize] * share
        });
        let power = outlook[Good::Power as usize] * 100;
        Values { goods, power }
    }

    /// Units of Power this plot takes on this job beyond the one that a plot takes on
    /// most worlds, which every human is reckoned to cost.
    fn more_power(&self, plot: PlotId, job: Good) -> i32 {
        let takes = self.colony.power_for(plot, job, &self.rules.production);
        i32::from(takes) - i32::from(job != Good::Power)
    }

    /// What a human on this job on this plot would make in a round, in tenths
    /// of a credit, at those `values`, less what the plot takes beyond the usual.
    pub fn worth(&self, plot: PlotId, job: Good, values: &Values) -> i32 {
        self.weigh(self.output(plot, job), (plot, job), values)
    }

    /// The same for a plot that makes so many tenths of a unit.
    fn weigh(&self, output: i32, (plot, job): (PlotId, Good), values: &Values) -> i32 {
        let power = self.more_power(plot, job) * 10 * values.power;
        (output * values.goods[job as usize] - power) / 100
    }

    /// The best job for a plot, and what it is worth.
    pub fn best_job(&self, plot: PlotId, values: &Values) -> (Good, i32) {
        // `max_by_key` keeps the last of equals, so look from the end.
        let jobs = self.rules.goods().rev();
        jobs.map(|job| (job, self.worth(plot, job, values)))
            .max_by_key(|(_, worth)| *worth)
            .unwrap_or((Good::Rations, 0))
    }

    /// The bot's own plots.
    fn own(&self) -> impl Iterator<Item = PlotId> {
        PlotId::all().filter(|plot| self.colony.plot(*plot).owner == Some(self.seat))
    }

    /// Its plots that wait for a human.
    pub fn waiting(&self) -> impl Iterator<Item = PlotId> {
        self.own()
            .filter(|plot| self.colony.plot(*plot).human.is_none())
    }

    /// One of its plots that is under sand, if it can pay for the outfit that the
    /// human there needs.
    pub fn buried(&self) -> Option<PlotId> {
        let outfit = self.colony.outfit_price(self.seat, false, self.rules);
        let can_pay = self.colony.holding(self.seat).credits >= outfit;
        let mut own = self.own().filter(|_| can_pay);
        own.find(|plot| self.colony.plot(*plot).is_buried())
    }

    /// The job worth most on any of its empty plots, and what it is worth.
    pub fn best_waiting(&self, values: &Values) -> (Good, i32) {
        let jobs = self.waiting().map(|plot| self.best_job(plot, values));
        jobs.max_by_key(|(_, worth)| *worth)
            .unwrap_or((Good::Rations, 0))
    }

    /// What another outfit costs it for a human who has one.
    pub fn next_outfit(&self) -> i32 {
        self.colony.outfit_price(self.seat, true, self.rules)
    }

    /// Whether another job that brings this much `more` in a round is worth the way
    /// and the outfit.
    pub fn is_worth_moving(&self, more: i32) -> bool {
        let bots = &self.rules.bots;
        let outfit = self.next_outfit() / i32::from(bots.outfit_rounds.get());
        more >= (i32::from(bots.retrain_gain) + outfit) * 10
    }

    /// The plot whose human would bring the most more on another job, if that
    /// is worth the way.
    pub fn misplaced(&self) -> Option<PlotId> {
        let gain = |plot: PlotId| {
            let job = self.colony.plot(plot).makes()?;
            // As things are once it is picked up, or it would be put back.
            let mut colony = self.colony.clone();
            colony.plots[usize::from(plot.0)].human = None;
            let eye = Eye {
                colony: &colony,
                ..*self
            };
            let values = eye.values();
            let more = eye.best_job(plot, &values).1 - eye.worth(plot, job, &values);
            self.is_worth_moving(more).then_some((plot, more))
        };
        let gains = self.own().filter_map(gain);
        gains.max_by_key(|(_, more)| *more).map(|(plot, _)| plot)
    }

    /// The plot of its own it would most like surveyed, if Nepeta could beat
    /// the best job there.
    pub fn unsurveyed(&self) -> Option<PlotId> {
        if !self.rules.has_nepeta {
            return None;
        }
        let values = self.values();
        let hunch = self.rules.bots.hunch.into();
        let hope = |plot| self.weigh(hunch, (plot, Good::Nepeta), &values);
        let hopes = self
            .own()
            .filter(|plot| self.colony.plot(*plot).richness.is_none())
            .map(|plot| (plot, hope(plot) - self.best_job(plot, &values).1));
        hopes
            .filter(|(_, more)| *more > 0)
            .max_by_key(|(_, more)| *more)
            .map(|(plot, _)| plot)
    }

    /// What a human ready for work costs, in credits.
    pub fn human_cost(&self) -> i32 {
        self.colony.human_price + self.colony.outfit_price(self.seat, false, self.rules)
    }

    /// Whether a human on one of its empty plots brings in what it costs before
    /// the game is over.
    pub fn pays_back(&self) -> bool {
        let plain = self.plain_values();
        let upkeep = (plain.goods[Good::Rations as usize] + plain.power) / 100;
        let (_, worth) = self.best_waiting(&plain);
        let earns = (worth / 10 - upkeep) * (self.rounds_left() + 1);
        earns + i32::from(self.rules.standings.human) >= self.human_cost()
    }

    /// What the next visit to The Vet is worth to it beyond what the Alloy would sell
    /// for, for a human with this job and so many upgrades: what they make more over
    /// this many harvests, and what they count for more. `None` after the last visit,
    /// when it takes more than this much Alloy, and when it doesn't pay.
    pub fn upgrade_gain(
        &self,
        (job, upgrades): (Good, u8),
        harvests: i32,
        alloy: i32,
    ) -> Option<i32> {
        let takes = self.rules.turn.next_visit(upgrades);
        let takes = takes.filter(|takes| *takes <= alloy)?;
        let outlook = self.outlook();
        let makes = i32::from(self.rules.production.upgrade) * harvests * outlook[job as usize];
        let counts = i32::from(self.rules.standings.upgrades[usize::from(upgrades)]);
        let gain = makes + counts - takes * outlook[Good::Alloy as usize];
        (gain > 0).then_some(gain)
    }

    /// The plot whose human gains it the most at The Vet over this many harvests, for
    /// no more than this much Alloy, if any does.
    pub fn next_patient(&self, harvests: i32, alloy: i32) -> Option<PlotId> {
        let gains = self.own().filter_map(|id| {
            let plot = self.colony.plot(id);
            let human = (plot.makes()?, plot.human?.upgrades);
            Some((self.upgrade_gain(human, harvests, alloy)?, id))
        });
        gains.max_by_key(|(gain, _)| *gain).map(|(_, id)| id)
    }

    /// The plot nearest `from` whose human it would stir up: one of whoever is
    /// ahead of the other rivals and has anybody left to stir up.
    fn victim(&self, from: PlotId) -> Option<PlotId> {
        let rivals = self.colony.ranking().into_iter();
        let mut rivals = rivals.filter(|seat| *seat != self.seat);
        rivals.find_map(|seat| {
            let plots = PlotId::all().filter(|id| {
                let plot = self.colony.plot(*id);
                let is_stirred = plot.is_incited() || self.stirred.contains(id);
                plot.owner == Some(seat) && plot.human.is_some() && !is_stirred
            });
            plots.min_by_key(|plot| from.steps_to(*plot))
        })
    }

    /// Something to do outside with time to spare, as near to `from` as can be:
    /// incite a rival's human unless it has, put a stop to a plotter of its own,
    /// have a human work late where that pays, and then stop another trader's
    /// plotter.
    pub fn chore(&self, from: PlotId, has_incited: bool) -> Option<(PlotId, Input)> {
        let incites = self.weights.incites && !has_incited;
        let victim = incites.then(|| self.victim(from)).flatten();
        let near = |plot: &PlotId| from.steps_to(*plot);
        let calms = self.weights.calms;
        let plots = |plot: &PlotId| self.colony.plot(*plot).is_plotting();
        let own = self.own().filter(|_| calms != Calms::Nobody).filter(plots);
        let inspect = |plot| (plot, Input::Inspect);
        victim
            .map(|plot| (plot, Input::Incite))
            .or_else(|| own.min_by_key(near).map(inspect))
            .or_else(|| {
                let late = self.worth_overwork().min_by_key(near)?;
                Some((late, Input::Overwork))
            })
            .or_else(|| {
                let anyones = PlotId::all().filter(|_| calms == Calms::Everyone);
                anyones.filter(plots).min_by_key(near).map(inspect)
            })
    }

    /// Its plots where what a human makes by working late is worth enough to it.
    /// Nobody does in the last round.
    fn worth_overwork(&self) -> impl Iterator<Item = PlotId> {
        let least = self.weights.overwork.map(i32::from);
        let least = least.filter(|_| self.rounds_left() > 0);
        let sought = least.map(|least| (least, self.outlook()));
        let units = i32::from(self.rules.production.overwork);
        self.own().filter(move |plot| {
            let plot = self.colony.plot(*plot);
            let job = plot.makes().filter(|_| !plot.is_overworked());
            job.zip(sought)
                .is_some_and(|(job, (least, outlook))| units * outlook[job as usize] >= least)
        })
    }

    /// Units of `good` it wants beyond what the auction counts as its need:
    /// upkeep for the human it can buy next round, none of the Alloy for The Vet
    /// when an upgrade doesn't pay, and none of the Nepeta for whoever it gives no soup.
    pub fn ahead(&self, good: Good) -> i32 {
        let units = match good {
            Good::Rations => 1,
            Good::Power => self.rules.production.power.into_iter().max().unwrap_or(0),
            Good::Alloy => {
                let need = self.colony.vet_alloy(self.seat, self.rules);
                let pays = self.next_patient(self.rounds_left(), need).is_some();
                return if pays { 0 } else { -need };
            }
            Good::Nepeta => {
                let need = self.colony.soup(self.seat, self.rules);
                return self.wanted_soup(need) - need;
            }
        };
        let can_buy = self.colony.holding(self.seat).credits >= self.human_cost();
        let is_due = can_buy && self.rounds_left() > 0;
        i32::from(is_due) * i32::from(self.rules.bots.stock_ahead) * i32::from(units)
    }

    /// How many of its `all` humans it wants soup for: everyone while Nepeta is cheap
    /// enough, and otherwise those who plot.
    fn wanted_soup(&self, all: i32) -> i32 {
        let price = self.colony.prices[Good::Nepeta as usize];
        match self.rules.bots.soup {
            None => 0,
            Some(most) if price <= i32::from(most) => all,
            Some(_) => {
                let humans = self.colony.humans(self.seat);
                let plotters = humans.filter(|human| human.plotting != Plotting::No);
                let eaters = plotters.filter(Worker::is_in_time_for_soup);
                all.min(eaters.count() as i32)
            }
        }
    }

    /// The most it would pay for a plot, in credits: some rounds of its best
    /// job there and some of what it counts for in a standing, trusted to this
    /// `whim` in percent. It keeps enough to put a human on it.
    pub fn price(&self, plot: PlotId, whim: i32) -> i32 {
        let bots = &self.rules.bots;
        // At what goods fetch: being short of one sways which plot it is after,
        // and is no reason to pay more than a plot brings in.
        let (_, worth) = self.best_job(plot, &self.plain_values());
        let rounds = i32::from(bots.land_rounds).min(self.rounds_left() + 1);
        let counts = i32::from(self.rules.standings.plot) * i32::from(bots.land_share) / 100;
        let purse = self.colony.holding(self.seat).credits - self.human_cost();
        ((worth * rounds / 10 + counts) * whim / 100).min(purse)
    }
}

/// A bot in a land rush.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::bots) struct Race {
    /// The tick it gets going.
    pub start_at: u64,
    /// The plot it is after.
    pub target: Option<PlotId>,
}

impl Race {
    /// What it does with this tick. `whim` is how far to trust a worth, in
    /// percent, asked once for each plot.
    pub fn input(
        &mut self,
        (view, rush): (&View, &LandRush),
        eye: &Eye,
        whim: impl FnMut() -> i32,
    ) -> Input {
        let seat = usize::from(eye.seat.0);
        if view.tick < self.start_at || rush.has_plot[seat] || rush.claims[seat].is_some() {
            return Input::Walk(None);
        }
        let cursor = rush.cursors[seat];
        let is_free = |plot: &PlotId| eye.colony.plot(*plot).is_free();
        if !self.target.as_ref().is_some_and(is_free) {
            self.target = best_plot(cursor, eye, whim);
        }
        let Some(target) = self.target else {
            return Input::Walk(None);
        };
        let (across, down) = between(cursor, target);
        Direction::from_axes(across, down).map_or(Input::Act, |way| Input::Walk(Some(way)))
    }
}

/// How many plots `to` is right of and below `from`.
fn between(from: PlotId, to: PlotId) -> (i32, i32) {
    (
        i32::from(to.column()) - i32::from(from.column()),
        i32::from(to.row()) - i32::from(from.row()),
    )
}

/// The free plot worth most, less the walk there.
fn best_plot(from: PlotId, eye: &Eye, mut whim: impl FnMut() -> i32) -> Option<PlotId> {
    let values = eye.values();
    let free = PlotId::all().filter(|plot| eye.colony.plot(*plot).is_free());
    free.max_by_key(|plot| {
        let worth = eye.best_job(*plot, &values).1 * whim() / 100;
        worth - 10 * i32::from(from.steps_to(*plot)) * i32::from(eye.rules.bots.stroll)
    })
}
