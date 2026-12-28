//! What happens to the whole colony, once a round: a card from the world's
//! deck, between the traders' turns and production.

use std::iter;

use serde::{Deserialize, Serialize};

use super::Secrets;
use super::colony::{Colony, Good, PlotId, Terrain};
use super::dice::Dice;
use super::rules::Rules;
use super::walk::COLUMNS;
use super::{SeatId, World};

/// The numbers the colony's events run on.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventRules {
    /// How long its scene takes.
    pub ticks: u16,
    /// What a Power plot makes more in a solar flare.
    pub flare: u8,
    /// How much an Alloy plot makes in a gravity quake, in percent.
    pub quake: u16,
    /// How many pairs of plots swap their Nepeta in one.
    pub shaken: u8,
    /// What each plot makes less on a holiday.
    pub holiday: u8,
    /// How much a holiday takes off Unrest, in hundredths of a point.
    pub rest: u16,
    /// What each human at work costs its trader when they have a union.
    pub dues: u16,
    /// How much Unrest rises for each one a trader can't pay for, in hundredths of
    /// a point.
    pub unpaid: u16,
    /// How many plots a sandstorm buries.
    pub buried: u8,
    /// How many plots side by side an eruption covers.
    pub lava: u8,
    /// How far from the plot a rock hits it stops others, in steps of which a diagonal
    /// one is one.
    pub crash: u8,
    /// How rich in Nepeta the plot is that it hit.
    pub crater: u8,
}

/// Something that happens to the whole colony.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ColonyEvent {
    /// Power plots make more.
    SolarFlare,
    /// The Rations plots in one row make nothing.
    CropBlight,
    /// Alloy plots make less, and some Nepeta is somewhere else.
    GravityQuake,
    /// The store loses its Alloy.
    RaiderFleet,
    /// The Depot is filled.
    SupplyShuttle,
    /// Every plot makes less, and the humans mind less.
    HumanHoliday,
    /// Traders pay for each human at work, or the humans mind more.
    UnionDrive,
    /// Temperate's own disaster: Fertile plots make nothing.
    Flood,
    /// Desert's own: some plots at work are under sand until their humans are
    /// fetched and have a new outfit.
    Sandstorm,
    /// The Penal colony's own: the humans rise once it has been told.
    Jailbreak,
    /// The Jungle's own: plots at work on Power make nothing.
    Overgrowth,
    /// Volcanic's own: some plots side by side make nothing, and are Hills from the next
    /// round on.
    Eruption,
    /// The Ice moon's own: plots at work make nothing but those that are warm.
    DeepFreeze,
    /// The Asteroid belt's own: a rock hits a plot at work. It and those round it make
    /// nothing, and everybody sees the Nepeta it has uncovered.
    Collision,
}

impl ColonyEvent {
    /// Every event, in order.
    pub const ALL: [Self; 14] = [
        Self::SolarFlare,
        Self::CropBlight,
        Self::GravityQuake,
        Self::RaiderFleet,
        Self::SupplyShuttle,
        Self::HumanHoliday,
        Self::UnionDrive,
        Self::Flood,
        Self::Sandstorm,
        Self::Jailbreak,
        Self::Overgrowth,
        Self::Eruption,
        Self::DeepFreeze,
        Self::Collision,
    ];
}

/// An event and the plots it stops.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Happening {
    /// What happened.
    pub event: ColonyEvent,
    /// The plots that make nothing this round for it. A collision's first one is the one
    /// that was hit.
    pub struck: Vec<PlotId>,
}

impl World {
    /// The colony's events in the order they will come, the last one first.
    pub(in crate::sim) fn deck(&self, dice: &mut Dice) -> Vec<ColonyEvent> {
        let cards = |(event, count): &(ColonyEvent, u8)| vec![*event; usize::from(*count)];
        let mut deck: Vec<_> = self.events.iter().flat_map(cards).collect();
        dice.shuffle(&mut deck);
        deck
    }
}

impl Happening {
    /// What a plot at work on `job` that would have made `made` makes with this going
    /// on.
    pub(in crate::sim) fn adjust(&self, made: i32, job: Good, rules: &EventRules) -> i32 {
        match (self.event, job) {
            (ColonyEvent::SolarFlare, Good::Power) => made + i32::from(rules.flare),
            (ColonyEvent::GravityQuake, Good::Alloy) => made * i32::from(rules.quake) / 100,
            (ColonyEvent::HumanHoliday, _) => made - i32::from(rules.holiday),
            _ => made,
        }
    }
}

/// Turns the deck's next card and does what it says at once, but for what the
/// plots will make, for a jailbreak and for what lava leaves. Without a card left
/// nothing happens.
pub(in crate::sim) fn draw(
    (colony, secrets): (&mut Colony, &mut Secrets),
    rules: &Rules,
    dice: &mut Dice,
) -> Option<ColonyEvent> {
    let event = secrets.deck.pop()?;
    let events = &rules.events;
    let struck = struck((event, rules), colony, dice);
    match event {
        ColonyEvent::GravityQuake => secrets.shake(usize::from(events.shaken), colony.port, dice),
        ColonyEvent::RaiderFleet => colony.store[Good::Alloy as usize] = 0,
        ColonyEvent::SupplyShuttle => colony.depot = colony.depot.max(rules.turn.depot.into()),
        ColonyEvent::HumanHoliday => secrets.stir(-i32::from(events.rest)),
        ColonyEvent::UnionDrive => secrets.stir(collect(colony, events)),
        ColonyEvent::Sandstorm => {
            for plot in &struck {
                if let Some(human) = &mut colony.plot_mut(*plot).human {
                    human.is_buried = true;
                }
            }
        }
        ColonyEvent::Collision => {
            if let Some(hit) = struck.first()
                && rules.has_nepeta
            {
                secrets.uncover(*hit, events.crater);
            }
        }
        ColonyEvent::SolarFlare
        | ColonyEvent::CropBlight
        | ColonyEvent::Flood
        | ColonyEvent::Jailbreak
        | ColonyEvent::Overgrowth
        | ColonyEvent::Eruption
        | ColonyEvent::DeepFreeze => {}
    }
    colony.happening = Some(Happening { event, struck });
    Some(event)
}

/// Ends what is going on as a round opens. Lava has cooled into Hills by then.
pub(in crate::sim) fn end(colony: &mut Colony) {
    if let Some(Happening {
        event: ColonyEvent::Eruption,
        struck,
    }) = colony.happening.take()
    {
        for plot in struck {
            colony.plot_mut(plot).terrain = Some(Terrain::Hills);
        }
    }
}

/// The plots an event stops. A blight takes a row that has a Rations plot, and
/// sand and a rock fall only where someone works.
fn struck((event, rules): (ColonyEvent, &Rules), colony: &Colony, dice: &mut Dice) -> Vec<PlotId> {
    let at_work = || PlotId::all().filter(|plot| colony.plot(*plot).makes().is_some());
    match event {
        ColonyEvent::CropBlight => {
            let grows = |plot: &PlotId| colony.plot(*plot).makes() == Some(Good::Rations);
            let crops: Vec<_> = PlotId::all().filter(grows).collect();
            let row = dice.pick(&crops).map(PlotId::row);
            let is_in = |plot: &PlotId| Some(plot.row()) == row;
            crops.into_iter().filter(is_in).collect()
        }
        ColonyEvent::Overgrowth => {
            let makes = |plot: &PlotId| colony.plot(*plot).makes() == Some(Good::Power);
            PlotId::all().filter(makes).collect()
        }
        ColonyEvent::Eruption => crack(rules.events.lava.into(), colony, dice),
        ColonyEvent::DeepFreeze => {
            let is_cold = |plot: &PlotId| !colony.is_warm(*plot, &rules.production);
            at_work().filter(is_cold).collect()
        }
        ColonyEvent::Collision => {
            let plots: Vec<_> = at_work().collect();
            let Some(hit) = dice.pick(&plots) else {
                return Vec::new();
            };
            let is_near = |plot: &PlotId| {
                (1..=rules.events.crash).contains(&hit.steps_to(*plot)) && *plot != colony.port
            };
            let near = PlotId::all().filter(is_near);
            iter::once(hit).chain(near).collect()
        }
        ColonyEvent::Flood => {
            let is_low = |plot: &PlotId| colony.plot(*plot).terrain == Some(Terrain::Fertile);
            PlotId::all().filter(is_low).collect()
        }
        ColonyEvent::Sandstorm => {
            let mut plots: Vec<_> = at_work().collect();
            dice.shuffle(&mut plots);
            plots.truncate(rules.events.buried.into());
            plots
        }
        _ => Vec::new(),
    }
}

/// So many plots side by side in a row, away from the base. Somebody works on one of
/// them, and not all are Hills yet. There may be none such.
fn crack(length: usize, colony: &Colony, dice: &mut Dice) -> Vec<PlotId> {
    let all: Vec<PlotId> = PlotId::all().collect();
    let is_one = |plots: &&[PlotId]| {
        let land = || plots.iter().map(|plot| colony.plot(*plot));
        land().all(|plot| plot.terrain.is_some())
            && land().any(|plot| plot.terrain != Some(Terrain::Hills))
            && land().any(|plot| plot.human.is_some())
    };
    let rows = all.chunks(COLUMNS as usize);
    let cracks = rows.flat_map(|row| row.windows(length.max(1)));
    let cracks: Vec<&[PlotId]> = cracks.filter(is_one).collect();
    dice.pick(&cracks).unwrap_or_default().to_vec()
}

/// Takes the union's dues from everyone, and returns how much more the humans
/// mind for those nobody could pay for.
fn collect(colony: &mut Colony, rules: &EventRules) -> i32 {
    let dues = i32::from(rules.dues);
    let unpaid = SeatId::ALL.map(|seat| {
        let humans = colony.jobs(seat).count() as i32;
        let holding = colony.holding_mut(seat);
        let paid = humans.min(holding.credits / dues.max(1));
        holding.credits -= paid * dues;
        humans - paid
    });
    unpaid.iter().sum::<i32>() * i32::from(rules.unpaid)
}
