//! Where whispers carry only so far: who hears whom.

use super::unrest::ask;
use super::*;

/// Your turn with the cat here, in a colony where every human on the map plots, every
/// other one of them incited, and whispers carry one plot.
fn restless(place: Place) -> Game {
    let mut game = rushing(3000);
    until(&mut game, |phase| matches!(phase, Phase::Turn(_)));
    game.rules.unrest.earshot = Some(1);
    for (nth, plot) in game.colony.plots.iter_mut().enumerate() {
        let plotting = [Plotting::Yes, Plotting::Incited][nth % 2];
        plot.owner = plot.terrain.map(|_| RIVAL);
        plot.human = plot.terrain.map(|_| Worker {
            plotting,
            ..Worker::new(Good::Power)
        });
    }
    your_turn_at(&mut game, place);
    game
}

fn heard(game: &Game, seat: SeatId) -> Vec<PlotId> {
    let view = game.view(seat);
    PlotId::all()
        .filter(|plot| view.colony.plot(*plot).is_plotting())
        .collect()
}

#[test]
fn a_whisper_carries_to_a_cat_on_the_plot_or_next_to_it_on_its_turn() {
    for (at, plots) in [((6, 1), 9), ((0, 0), 4), ((8, 2), 6), ((5, 2), 8)] {
        let at = PlotId::at(at.0, at.1);
        let game = restless(Place::Map(at.middle()));
        let near = |plot: &PlotId| {
            let across = plot.column().abs_diff(at.column());
            let down = plot.row().abs_diff(at.row());
            across <= 1 && down <= 1 && *plot != game.colony.port
        };
        let expected: Vec<_> = PlotId::all().filter(near).collect();
        assert_eq!(expected.len(), plots);
        assert_eq!(heard(&game, YOU), expected);
        let told = game.view(YOU).colony;
        assert_eq!(told.plot(at), game.colony.plot(at), "as they are");
        for other in [RIVAL, SeatId(2), SeatId(3)] {
            assert_eq!(heard(&game, other), [], "it isn't their turn");
        }
    }
}

#[test]
fn nobody_hears_a_whisper_from_the_base_or_when_no_turn_is_on() {
    let mut game = restless(Place::Port(CORRIDOR.middle()));
    assert_eq!(heard(&game, YOU), []);
    for phase in [Phase::Over, Phase::Happening { scene: 3, left: 3 }] {
        game.phase = phase;
        assert!(
            SeatId::ALL
                .iter()
                .all(|seat| heard(&game, *seat).is_empty())
        );
    }
}

#[test]
fn everyone_hears_all_of_them_where_whispers_carry() {
    let mut game = restless(Place::Port(CORRIDOR.middle()));
    game.rules.unrest.earshot = None;
    for seat in SeatId::ALL {
        assert_eq!(heard(&game, seat).len(), PLOTS - 1);
    }
}

#[test]
fn a_view_says_the_same_whoever_plots_out_of_earshot() {
    let views = [Plotting::No, Plotting::Yes, Plotting::Incited].map(|plotting| {
        let mut game = restless(Place::Map(PlotId::at(1, 1).middle()));
        for plot in PlotId::all().filter(|plot| plot.column() > 2 && *plot != PlotId::at(4, 2)) {
            worker(&mut game, plot).plotting = plotting;
        }
        SeatId::ALL.map(|seat| format!("{:?}", game.view(seat)))
    });
    assert_eq!(views[0], views[1]);
    assert_eq!(views[0], views[2]);
}

#[test]
fn everyone_knows_the_mood_and_who_incites_out_of_earshot_too() {
    let at = PlotId::at(6, 1);
    let mut game = restless(Place::Map(at.middle()));
    worker(&mut game, at).plotting = Plotting::No;
    game.colony.mood = Mood::Angry;
    // Events go to everyone, and this one names the plot.
    assert_eq!(ask(&mut game, Input::Incite), [did_on(at, Deed::Incite)]);
    for seat in SeatId::ALL {
        assert_eq!(game.view(seat).colony.mood, Mood::Angry);
        assert_eq!(heard(&game, seat).contains(&at), seat == YOU);
    }
}
