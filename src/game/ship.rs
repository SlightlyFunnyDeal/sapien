//! The opening: the ship coming down on the base, the traders walking out to
//! the first table, and the ship leaving once it is read.

use bevy_app::{App, Startup};
use bevy_ecs::prelude::{Commands, Component, Local, Query, Res, With};
use bevy_transform::components::Transform;
use plurimus::sprite::PixelBlock;

use super::art::{self, Art, CAT_WALK, SHIP};
use super::canvas::Canvas;
use super::layout::{COLONY, Layout, SUMMARY, Screen};
use super::letters::INK;
use super::play::{Play, pixels};
use super::sprite::{self, SpriteSize};
use super::summary::{self, cat_place};
use super::walkers::Stride;
use crate::sim::{Phase, SeatId, VIEW_WIDTH};

/// How many steps the ship shrinks in, by half at the most, before it is gone
/// into the base.
const STEPS: usize = 3;
/// The most halvings it is drawn with, 8 pixels: any smaller is lost on the
/// base.
const SMALLEST: usize = 2;
/// How far the ship overshoots the base, in the rules' pixels, where the map goes
/// on that far.
const OVERSHOOT: f32 = 36.0;
/// How far off the edge the ship starts and ends, in the rules' pixels.
const OFF: f32 = 16.0;
/// How many ticks apart the traders come out.
const APART: u16 = 15;
/// How far down the area the traders walk in, in its own pixels at the
/// smallest size, for their tops.
const WALKWAY: f32 = 66.0;
/// Above the map and everything on it.
const SHIP_Z: f32 = 5.0;

/// The ship.
#[derive(Component, Debug)]
pub(in crate::game) struct Ship;

/// The ground the traders walk out on.
#[derive(Component, Debug)]
pub(in crate::game) struct Ground;

/// A trader walking out, by seat.
#[derive(Component, Debug)]
pub(in crate::game) struct Walker(SeatId);

/// Where the ship is: its middle in the rules' pixels, and how many steps into
/// the base. With [`STEPS`] it is gone.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::game) struct Sighting {
    pub centre: (f32, f32),
    pub shrunk: usize,
    /// Whether its nose is to the right.
    pub faces_right: bool,
}

/// How far across the map ends.
pub(in crate::game) const WIDTH: f32 = VIEW_WIDTH as f32;

/// The ship `done` of the way down on the base at `port`: in fast from the far
/// side, or the right of a base in the middle, past it, back slowly, then into it
/// in steps.
pub(in crate::game) fn landing(port: (f32, f32), done: f32) -> Sighting {
    let faces_right = port.0 > WIDTH / 2.0;
    let (from, past) = if faces_right {
        (-OFF, port.0 + OVERSHOOT)
    } else {
        (WIDTH + OFF, port.0 - OVERSHOOT)
    };
    let past = past.clamp(0.0, WIDTH);
    let x = match done {
        d if d < 0.19 => lerp(from, port.0, d / 0.19),
        d if d < 0.34 => lerp(port.0, past, (d - 0.19) / 0.15),
        d if d < 0.78 => lerp(past, port.0, (d - 0.34) / 0.44),
        _ => port.0,
    };
    let shrunk = steps((done - 0.78) / 0.22);
    Sighting {
        centre: (x, port.1),
        shrunk,
        faces_right,
    }
}

/// The ship `done` of the way up from the base at `port`: out of it in steps,
/// then slowly off the far edge, or the left one from the middle.
pub(in crate::game) fn leaving(port: (f32, f32), done: f32) -> Sighting {
    let faces_right = port.0 < WIDTH / 2.0;
    let edge = if faces_right { WIDTH + OFF } else { -OFF };
    let x = lerp(port.0, edge, ((done - 0.3) / 0.7).clamp(0.0, 1.0));
    Sighting {
        centre: (x, port.1),
        shrunk: STEPS - steps(done / 0.3),
        faces_right,
    }
}

/// How many of the steps are taken `done` of the way through them.
fn steps(done: f32) -> usize {
    (done.clamp(0.0, 1.0) * STEPS as f32).floor() as usize
}

pub(in crate::game) fn lerp(from: f32, to: f32, done: f32) -> f32 {
    from + (to - from) * done
}

/// Where the ship is now, if it is in the sky.
fn sighting(play: &Play) -> Option<Sighting> {
    let view = play.view();
    let rules = &play.rules().opening;
    let port = pixels(view.colony.port.middle());
    match view.phase {
        Phase::Arrival(flight) if walking_out(play).is_none() => {
            let left = flight.left - rules.walk_ticks;
            let done = 1.0 - f32::from(left) / f32::from(rules.flight_ticks);
            Some(landing(port, done))
        }
        Phase::Departure(flight) => {
            let done = 1.0 - f32::from(flight.left) / f32::from(rules.departure_ticks);
            Some(leaving(port, done))
        }
        _ => None,
    }
}

/// How many ticks the traders have been walking out, once the ship is down.
pub(in crate::game) fn walking_out(play: &Play) -> Option<u16> {
    let walk = play.rules().opening.walk_ticks;
    match play.view().phase {
        Phase::Arrival(flight) if flight.left <= walk => Some(walk - flight.left),
        _ => None,
    }
}

fn spawn(mut commands: Commands) {
    commands.spawn((Ship, PixelBlock::default(), Transform::default(), COLONY));
    commands.spawn((Ground, PixelBlock::default(), Transform::default(), SUMMARY));
    for seat in SeatId::ALL {
        let body = (PixelBlock::default(), Transform::default(), SUMMARY);
        commands.spawn((Walker(seat), Stride::default(), body));
    }
}

/// How many times the ship's sprite is halved at `size`, `shrunk` steps into
/// the base.
fn halvings(size: SpriteSize, shrunk: usize) -> usize {
    (usize::from(size == SpriteSize::Half) + shrunk).min(SMALLEST)
}

/// Draws the ship where it is in the sky, at its size.
pub(in crate::game) fn draw_ship(
    play: Res<Play>,
    art: Res<Art>,
    screen: Res<Screen>,
    mut drawn: Local<Option<(SpriteSize, usize, bool)>>,
    mut ship: Query<(&mut PixelBlock, &mut Transform), With<Ship>>,
) {
    for (mut sprite, mut transform) in &mut ship {
        let shown = screen
            .0
            .zip(sighting(&play))
            .filter(|(_, it)| it.shrunk < STEPS);
        let Some((layout, sighting)) = shown else {
            if drawn.take().is_some() {
                sprite.rows.clear();
            }
            continue;
        };
        let now = (layout.sprites(), sighting.shrunk, sighting.faces_right);
        if *drawn != Some(now) {
            *drawn = Some(now);
            sprite.rows = sprite::shrunk(SHIP, halvings(now.0, now.1));
            sprite.palette = art::palette(&art.ship);
            sprite.mirrored = sighting.faces_right;
        }
        let size = sprite::size(&sprite.rows);
        let centre = (
            layout.scaled(sighting.centre.0),
            layout.scaled(sighting.centre.1),
        );
        let at = (
            (centre.0 - size.0 as f32 / 2.0).floor(),
            (centre.1 - size.1 as f32 / 2.0).floor(),
        );
        *transform = layout.place(at, size, SHIP_Z);
    }
}

/// Draws the traders walking out of the ship to their places at the table:
/// in from the right in seat order, along the bottom, and up.
pub(in crate::game) fn draw_walk_out(
    play: Res<Play>,
    art: Res<Art>,
    screen: Res<Screen>,
    mut walkers: Query<(&Walker, &mut Stride, &mut PixelBlock, &mut Transform)>,
) {
    let shown = screen.0.zip(walking_out(&play));
    let ranking = summary::ranking(play.view());
    for (Walker(seat), mut stride, mut sprite, mut transform) in &mut walkers {
        let Some((layout, ticks)) = shown else {
            stride.hide(&mut sprite);
            continue;
        };
        let rank = ranking.iter().position(|it| it == seat).unwrap_or_default();
        let path = path(&layout, rank);
        let started = ticks.saturating_sub(APART * u16::from(seat.0));
        let walk = play.rules().opening.walk_ticks.saturating_sub(APART * 4);
        let done = f32::from(started) / f32::from(walk.max(1));
        let (at, is_walking) = along(&path, done);
        let size = layout.sprites();
        if let Some(rows) = stride.rows(CAT_WALK, (size, u64::from(ticks)), is_walking) {
            sprite.rows = rows;
            sprite.palette = art.cat_palette(play.cat(*seat));
        }
        let size = sprite::size(&sprite.rows);
        *transform = layout.place((at.0.floor(), at.1.floor()), size, 1.0);
    }
}

/// Paints the floor the traders walk out on, once for each layout.
pub(in crate::game) fn draw_ground(
    play: Res<Play>,
    art: Res<Art>,
    screen: Res<Screen>,
    mut drawn: Local<Option<Layout>>,
    mut floor: Query<&mut PixelBlock, With<Ground>>,
) {
    let layout = screen.0.filter(|_| walking_out(&play).is_some());
    if *drawn == layout {
        return;
    }
    *drawn = layout;
    for mut sprite in &mut floor {
        sprite.rows = layout.map_or_else(Vec::new, |layout| Canvas::new(&layout, INK).into_rows());
        sprite.palette = vec![(INK, art.summary.floor.into())];
    }
}

/// The way a trader walks, by the top left of their cat: in from beyond the
/// right edge, along the walkway, and up to their place.
fn path(layout: &Layout, rank: usize) -> [(f32, f32); 3] {
    let (place, area_top) = cat_place(layout, rank);
    let factor = layout.sprites().factor() as f32;
    let walkway = area_top + WALKWAY * factor;
    let beyond = layout.pixels().0 as f32;
    [(beyond, walkway), (place.0, walkway), place]
}

/// Where along `path` a walker is, `done` of the way along it, and whether
/// they are still walking.
fn along(path: &[(f32, f32); 3], done: f32) -> ((f32, f32), bool) {
    let [start, turn, end] = *path;
    let first = start.0 - turn.0;
    let second = turn.1 - end.1;
    let gone = done.clamp(0.0, 1.0) * (first + second);
    let at = if gone < first {
        (start.0 - gone, start.1)
    } else {
        (turn.0, (turn.1 - (gone - first)).max(end.1))
    };
    (at, done > 0.0 && done < 1.0)
}

pub(in crate::game) fn install(app: &mut App) {
    app.add_systems(Startup, spawn);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ship_comes_in_from_the_right_overshoots_backs_up_and_sets_down() {
        let port = (72.0, 40.0);
        let at = |done| landing(port, done);
        assert!(at(0.0).centre.0 > VIEW_WIDTH as f32);
        assert_eq!(at(0.19).centre, port);
        assert!(at(0.3).centre.0 < port.0 - 20.0, "past the base");
        assert!(at(0.6).centre.0 < port.0 && at(0.6).centre.0 > at(0.34).centre.0);
        assert_eq!(at(0.7).shrunk, 0);
        let shrinking: Vec<_> = [0.8, 0.86, 0.94, 1.0].map(|done| at(done).shrunk).into();
        assert_eq!(shrinking, [0, 1, 2, 3]);
    }

    #[test]
    fn the_ship_rises_out_of_the_base_and_drifts_off_the_left() {
        let port = (72.0, 40.0);
        let at = |done| leaving(port, done);
        assert_eq!(at(0.0).shrunk, STEPS);
        assert_eq!(
            at(0.3),
            Sighting {
                centre: port,
                shrunk: 0,
                faces_right: false,
            }
        );
        assert!(at(1.0).centre.0 < 0.0);
    }

    #[test]
    fn a_base_at_an_edge_has_the_ship_from_the_far_side_and_back_there() {
        for (port, is_left) in [((8.0, 72.0), true), ((136.0, 40.0), false)] {
            let (from, away) = (landing(port, 0.0), leaving(port, 1.0));
            assert_eq!(from.centre.0 > WIDTH, is_left);
            assert_eq!(away.centre.0 > WIDTH, is_left);
            assert_ne!(from.faces_right, away.faces_right, "nose first");
            assert_eq!(from.faces_right, !is_left);
            let past = landing(port, 0.34).centre.0;
            assert!((0.0..=WIDTH).contains(&past), "half of it is in sight");
            assert_ne!(past, port.0, "past the base");
        }
    }

    #[test]
    fn the_ship_shrinks_but_never_below_what_can_be_seen() {
        let widths = |size| {
            let width = |shrunk| sprite::size(&sprite::shrunk(SHIP, halvings(size, shrunk))).0;
            [0, 1, 2].map(width)
        };
        assert_eq!(widths(SpriteSize::Full), [32, 16, 8]);
        assert_eq!(widths(SpriteSize::Half), [16, 8, 8]);
    }

    #[test]
    fn a_trader_walks_along_and_then_up_to_their_place() {
        let path = [(144.0, 66.0), (36.0, 66.0), (36.0, 10.0)];
        assert_eq!(along(&path, 0.0), ((144.0, 66.0), false));
        let corner = 108.0 / (108.0 + 56.0);
        let (x, y) = along(&path, corner).0;
        assert_eq!((x, y.round()), (36.0, 66.0));
        assert_eq!(along(&path, 0.9).0.0, 36.0);
        assert_eq!(along(&path, 1.5), ((36.0, 10.0), false));
    }
}
