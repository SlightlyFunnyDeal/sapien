//! What is known of a plot, in words.

use super::play::{Play, SEAT, name};
use crate::sim::{Phase, Plot, PlotId, SeatId, Terrain};

/// A plot, and whether a vent keeps it warm.
pub(in crate::game) fn plot(id: PlotId, play: &Play) -> (Plot, bool) {
    let colony = &play.view().colony;
    let is_warm = colony.is_warm(id, &play.rules().production);
    (*colony.plot(id), is_warm)
}

/// What is said of a plot that a vent keeps warm.
const fn warmth(is_warm: bool) -> &'static str {
    if is_warm { " It is warm." } else { "" }
}

/// What anyone may know of a plot, in the colour of whoever owns it.
pub(in crate::game) fn seen(id: PlotId, play: &Play) -> (SeatId, String) {
    let view = play.view();
    let (plot, is_warm) = plot(id, play);
    let Some(owner) = plot.owner else {
        let land = land(id, play);
        let text = if plot.is_free() {
            format!("{land} Nobody owns it yet.")
        } else {
            land
        };
        return (SEAT, text);
    };
    let kind = plot.terrain.map_or("", Terrain::name);
    let rich = plot.richness;
    let rich = rich.map_or_else(String::new, |rich| format!(", Nepeta {rich} of 4"));
    let land = format!("{kind}{rich}.{}", warmth(is_warm));
    let whose = match owner {
        SEAT => "Your".into(),
        _ => format!("{}'s", name(owner, view)),
    };
    let text = match plot.human {
        None => format!("{land} {whose} plot, with nobody at work."),
        Some(human) if human.is_buried => {
            format!("{land} {whose} human is under the sand here, with the outfit.")
        }
        Some(human) => {
            let kind = match human.upgrades {
                0 => "human",
                1 => "improved human",
                2 => "refitted human",
                _ => "rebuilt human",
            };
            let is_harvest = matches!(view.phase, Phase::Production(_));
            let made = match (plot.produced, is_harvest) {
                (0, false) => String::new(),
                (0, true) => ", nothing this round".into(),
                (units, false) => format!(", {units} last round"),
                (units, true) => format!(", {units} this round"),
            };
            let does = if plot.is_overworked() {
                "works late on"
            } else {
                "makes"
            };
            format!("{land} {whose} {kind} {does} {}{made}.", human.job.name())
        }
    };
    (owner, text)
}

/// What kind of plot it is and what it is good for.
pub(in crate::game) fn land(id: PlotId, play: &Play) -> String {
    let (plot, is_warm) = plot(id, play);
    let text = match plot.terrain {
        None => "The colony base.",
        Some(Terrain::Fertile) => "Fertile, good for Rations.",
        Some(Terrain::Flat) => "Flat, good for Power.",
        Some(Terrain::Hills) => "Hills, good for Alloy.",
        Some(Terrain::Mixed) => "Mixed, fair for anything.",
    };
    let rich = plot.richness;
    let rich = rich.map_or_else(String::new, |rich| format!(" Nepeta {rich} of 4."));
    format!("{text}{rich}{}", warmth(is_warm && plot.terrain.is_some()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::{Cat, Good, Plotting, Production, Rules, Worker, World, WorldId};

    #[test]
    fn a_human_on_a_plot_goes_by_what_the_vet_has_left_of_them() {
        let mut play = Play::new(Rules::standard(), 7, Cat::default());
        let kinds = ["human", "improved human", "refitted human", "rebuilt human"];
        for (upgrades, kind) in (0..).zip(kinds) {
            let mut human = Worker::new(Good::Power);
            human.upgrades = upgrades;
            play.stage(|view| {
                let plot = &mut view.colony.plots[0];
                (plot.owner, plot.human) = (Some(SEAT), Some(human));
            });
            let (_, text) = seen(PlotId(0), &play);
            assert!(text.contains(&format!("Your {kind} makes")), "{text}");
        }
    }

    #[test]
    fn a_plot_worked_late_says_so_when_it_is_looked_at_and_a_plotter_does_not() {
        let mut play = Play::new(Rules::standard(), 7, Cat::default());
        let mut human = Worker::new(Good::Power);
        let mut plot = *play.view().colony.plot(PlotId(0));
        plot.terrain = Some(Terrain::Flat);
        (plot.owner, plot.human) = (Some(SEAT), Some(human));
        let mut said = |plot| {
            play.stage(|view| view.colony.plots[0] = plot);
            seen(PlotId(0), &play).1
        };
        assert_eq!(said(plot), "Flat. Your human makes Power.");
        human.plotting = Plotting::Yes;
        let plotter = Plot {
            human: Some(human),
            ..plot
        };
        assert_eq!(said(plotter), said(plot), "noticing is the game");
        human.is_overworked = true;
        plot.human = Some(human);
        assert_eq!(said(plot), "Flat. Your human works late on Power.");
        human.is_buried = true;
        plot.human = Some(human);
        assert_eq!(
            said(plot),
            "Flat. Your human is under the sand here, with the outfit."
        );
    }

    #[test]
    fn what_a_plot_made_is_this_round_s_in_the_harvest_and_the_last_one_s_later() {
        let mut play = Play::new(Rules::standard(), 7, Cat::default());
        let harvest = Phase::Production(Production {
            shown: 4,
            left: 1,
            reading: Some(1),
        });
        let turn = play.view().phase.clone();
        for (phase, made, told) in [
            (&harvest, 4, "makes Power, 4 this round."),
            (&harvest, 0, "makes Power, nothing this round."),
            (&turn, 4, "makes Power, 4 last round."),
            (&turn, 0, "makes Power."),
        ] {
            play.stage(|view| {
                view.phase = phase.clone();
                let plot = &mut view.colony.plots[0];
                plot.owner = Some(SEAT);
                plot.human = Some(Worker::new(Good::Power));
                plot.produced = made;
            });
            let (_, text) = seen(PlotId(0), &play);
            assert!(text.ends_with(told), "{text}");
        }
    }

    #[test]
    fn warm_land_is_said_to_be_warm() {
        let rules = Rules::standard().on(&World::of(WorldId::IceMoon));
        let mut play = Play::new(rules, 7, Cat::default());
        play.stage(|view| {
            for plot in &mut view.colony.plots {
                plot.terrain = plot.terrain.map(|_| Terrain::Flat);
            }
            view.colony.plots[0].terrain = Some(Terrain::Fertile);
            view.colony.plots[1].richness = Some(3);
            view.colony.plots[9].owner = Some(SEAT);
            let beside = view.colony.port.next((1, 0));
            view.colony.plots[usize::from(beside.0)].terrain = Some(Terrain::Fertile);
        });
        assert_eq!(land(play.view().colony.port, &play), "The colony base.");
        assert_eq!(
            land(PlotId(1), &play),
            "Flat, good for Power. Nepeta 3 of 4. It is warm."
        );
        assert_eq!(land(PlotId(2), &play), "Flat, good for Power.");
        assert_eq!(
            seen(PlotId(9), &play).1,
            "Flat. It is warm. Your plot, with nobody at work."
        );
    }
}
