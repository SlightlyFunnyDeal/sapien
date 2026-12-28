//! The sale of a plot on screen: the map with the plot first, then the hall.

use super::*;
use crate::game::colony::{palette, plot_rows};
use crate::game::cursors;
use crate::game::play::name;
use crate::sim::Lot;

/// An app in its second round, where this seed has a sale, as it opens.
pub fn at_sale(size: TerminalSize) -> (App, PlotId) {
    let mut app = seeded_app(Duration::ZERO, size, 2);
    play_round(&mut app);
    press_key(&mut app, character(' '));
    run_until(&mut app, |phase| matches!(phase, Phase::Auction(_)));
    let plot = match market(&app).lot {
        Lot::Plot(plot) => plot,
        Lot::Good(good) => panic!("no sale but an auction of {good:?}"),
    };
    (app, plot)
}

fn smallest() -> TerminalSize {
    SMALLEST
}

fn run_to_the_hall(app: &mut App) {
    run_to_bidding(app);
    app.update();
}

#[test]
fn the_map_shows_the_plot_for_sale_in_a_box_that_blinks() {
    let (mut app, plot) = at_sale(smallest());
    app.update();
    let yellow = Color::from(Art::standard().hall.clock);
    // The left edge of the plot, halfway down.
    let (x, y) = (
        16 * u16::from(plot.column()),
        16 * u16::from(plot.row()) + 8,
    );
    let mut seen = Vec::new();
    for _ in 0..32 {
        seen.push(pixel(&app, x, y) == yellow);
        app.update();
    }
    let changes = seen.windows(2).filter(|pair| pair[0] != pair[1]).count();
    assert!((3..=4).contains(&changes), "{seen:?}");
    let frame = composed_frame(&app);
    let terrain = view(&app).colony.plot(plot).terrain.unwrap();
    assert!(frame.contains("ROUND 2 OF 9: LAND SALE"), "{frame}");
    let offer = format!("For sale: {}, ", terrain.name());
    assert!(frame.contains(&offer) && frame.contains("Bids start at 160."));
    assert!(
        !frame.contains("One plot"),
        "the hall's signs wait: {frame}"
    );
}

#[test]
fn the_hall_shows_the_bids_without_a_store() {
    let (mut app, _) = at_sale(smallest());
    run_to_the_hall(&mut app);
    write_key(&mut app, Key::ArrowUp);
    updates(&mut app, 12);
    insta::assert_snapshot!(composed_frame(&app));
}

/// An app on the Ice moon, whose first round has the sale of a plot by a vent.
fn at_a_warm_sale() -> (App, PlotId) {
    let mut rules = Rules::standard();
    (rules.market.sale.first_round, rules.market.sale.one_in) = (1, 1);
    let mut app = title_app(rules, Duration::ZERO, smallest(), 7);
    super::worlds::launch_on(WorldId::IceMoon, &mut app);
    land(&mut app);
    leave_table(&mut app);
    run_until(&mut app, |phase| matches!(phase, Phase::Auction(_)));
    let Lot::Plot(plot) = market(&app).lot else {
        panic!("no sale");
    };
    app.world_mut().resource_mut::<Play>().stage(|view| {
        view.colony.plots[usize::from(plot.0)].terrain = Some(Terrain::Fertile);
    });
    (app, plot)
}

#[test]
fn the_plot_for_sale_stands_in_the_hall() {
    stands_in_the_hall(at_sale(smallest()), false);
}

#[test]
fn a_warm_plot_for_sale_has_thawed_there_too() {
    stands_in_the_hall(at_a_warm_sale(), true);
}

fn stands_in_the_hall((mut app, plot): (App, PlotId), is_warm: bool) {
    run_to_the_hall(&mut app);
    let colony = view(&app).colony;
    let plot = *colony.plot(plot);
    let inks = palette(&Art::standard(), colony.world);
    let rows = plot_rows(SpriteSize::Half, colony.world, (plot, is_warm), None);
    for (down, row) in (0..).zip(&rows) {
        for (across, letter) in (0..).zip(row.chars()) {
            let is_box = |at: u16| !(2..14).contains(&at);
            let colour = if is_box(across) || is_box(down) {
                Art::standard().hall.clock.into()
            } else {
                inks.iter().find(|(ink, _)| *ink == letter).unwrap().1
            };
            // In the middle of the store's 20 pixels and of the track.
            assert_eq!(pixel(&app, 2 + across, 29 + down), colour);
        }
    }
}

#[test]
fn every_colour_of_a_map_and_of_the_box_has_a_letter_of_its_own() {
    for world in WorldId::ALL {
        let inks = palette(&Art::standard(), world).into_iter();
        let mut letters: Vec<_> = inks.map(|(ink, _)| ink).chain([cursors::INK]).collect();
        let all = letters.len();
        letters.sort_unstable();
        letters.dedup();
        assert_eq!(letters.len(), all, "{world:?}: {letters:?}");
    }
}

#[test]
fn the_bottom_line_names_the_leader_and_then_the_buyer_in_their_colour() {
    let (mut app, plot) = at_sale(smallest());
    run_to_the_hall(&mut app);
    assert!(composed_frame(&app).contains("Walk up to bid."));
    let mut last = None;
    while let Phase::Auction(now) = view(&app).phase {
        if let Some((seat, price)) = now.leader() {
            let leads = format!("{} leads with {price}.", name(seat, &view(&app)));
            assert!(composed_frame(&app).contains(&leads));
            assert_eq!(line_colour(&app), suit(seat.0.into()));
            last = Some((seat, price));
        }
        app.update();
    }
    let (seat, price) = last.expect("bots bid for land");
    assert_eq!(view(&app).colony.plot(plot).owner, Some(seat));
    let sold = format!("{} pays {price} for the plot.", name(seat, &view(&app)));
    assert!(composed_frame(&app).contains(&sold), "{sold}");
    assert_eq!(line_colour(&app), suit(seat.0.into()));
}

#[test]
fn the_manual_opens_at_land_sales() {
    let (mut app, _) = at_sale(smallest());
    press_key(&mut app, character('?'));
    assert!(composed_frame(&app).contains("Some rounds one more plot is sold"));
}
