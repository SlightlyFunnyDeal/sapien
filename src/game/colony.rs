//! The colony screen's map: terrain, the base and the owners' plots.

use bevy_app::{App, Startup};
use bevy_ecs::prelude::{Commands, Component, DetectChanges, Query, Res};
use bevy_transform::components::Transform;
use plurimus::ratatui_core::style::Color;
use plurimus::sprite::PixelBlock;

use super::art::{
    self, Art, BOWL, CRATER, CREEPERS, DUNE, FENCE, GATE, GREENHOUSE, JOB_ICONS, MOUND, OASIS,
    PORT, RIVER, SPRINGS, VENT,
};
use super::canvas::Canvas;
use super::layout::{Layout, PLOT, Screen};
use super::play::Play;
use super::scenes::{self, Scene, belt, ground, ice};
use super::sprite::{CLEAR, SpriteSize};
use super::whispers::PLACE;
use crate::sim::{
    Cat, ColonyEvent, Good, Happening, Plot, PlotId, SEATS, Suit, Terrain, VISITS, WorldId,
};

// Places inside a plot are in the rules' pixels, 16 to a side, and spread out
// as the plot grows.

/// Where the mounds of a Hills plot sit inside it, clear of each other.
/// Every other Hills plot leaves the last one out.
/// A Mixed plot has only the middle one.
const HILLS: [(usize, usize); 3] = [(1, 1), (8, 8), (1, 9)];
/// The same on a rock, which has no corners.
const ROCKY: [(usize, usize); 3] = [(5, 2), (8, 7), (1, 7)];
/// Where the square cleared to ground under a job icon starts, right and
/// down. It keeps the terrain's marks out of the icon.
const ICON_BACKING: usize = 1;
/// The side of that square, which leaves a pixel round the icon.
const ICON_BACKING_SIDE: usize = 9;

/// Where the mark of an upgraded human sits, right and down, and its side.
const UPGRADE: (usize, usize) = (11, 2);
const UPGRADE_SIDE: usize = 3;
/// Where its lenses sit in it after so many visits to The Vet, as on a die.
const LENSES: [&[(usize, usize)]; VISITS + 1] =
    [&[], &[(1, 1)], &[(0, 2), (2, 0)], &[(0, 2), (1, 1), (2, 0)]];
/// Where the sand on a buried plot starts, over the foot of the icon and inside
/// the owner's outline.
const SAND: (usize, usize) = (1, 7);
/// Where a greenhouse starts, under the icon. The dots stand on its floor.
const HOUSE: (usize, usize) = (2, 10);

pub(in crate::game) const GROUND: char = 'f';
pub(in crate::game) const MARK: char = 'm';

/// The letter each suit's colour has on the map, in the order of the suits.
pub(in crate::game) const SUIT_INKS: [char; 4] = ['0', '1', '2', '3'];
/// The letter each job's colour has on the map, in the order of the jobs.
pub(in crate::game) const JOB_INKS: [char; 4] = ['A', 'B', 'C', 'D'];
/// An upgrade's metal and eye.
const STEEL: char = 'S';
pub(in crate::game) const LENS: char = 'L';

/// The map on screen: one sprite the size of the world view, and the plots and
/// the step of a scene it shows.
#[derive(Component, Debug, Default)]
pub(in crate::game) struct Map(Vec<Plot>, Option<(ColonyEvent, u16)>);

/// The map as rows of letters, one a pixel: terrain marks, then what the
/// owners have put on top.
#[cfg(test)]
pub(in crate::game) fn map_rows(
    layout: &Layout,
    world: WorldId,
    plots: &[Plot],
    cats: [Cat; SEATS],
) -> Vec<String> {
    painted(layout, world, plots, cats).into_rows()
}

/// The map, for a scene to go over.
fn painted(layout: &Layout, world: WorldId, plots: &[Plot], cats: [Cat; SEATS]) -> Canvas {
    let mut canvas = Canvas::new(layout, GROUND);
    let owner = |plot: &Plot| Some(cats[usize::from(plot.owner?.0)].suit);
    canvas.settle(world, plots, owner);
    canvas
}

/// Three plots side by side as a world's map has them, a red trader's where somebody
/// works, once this event has struck the one in a column.
pub(in crate::game) fn strip_rows(
    size: SpriteSize,
    world: WorldId,
    plots: [Plot; 3],
    event: Option<(ColonyEvent, u8)>,
) -> Vec<String> {
    let pixels = usize::from(PLOT) * size.factor();
    let mut canvas = Canvas::blank((plots.len() * pixels, pixels), pixels, size, GROUND);
    canvas.settle(world, &plots, |plot| plot.human.map(|_| Suit::Red));
    // A vent warms its own plot and the ones beside it.
    finish(&mut canvas, world, |id| {
        (0..).zip(&plots).any(|(column, plot)| {
            plot.terrain == Some(Terrain::Fertile) && id.column().abs_diff(column) < 2
        })
    });
    if let Some((event, column)) = event {
        let happening = Happening {
            event,
            struck: vec![PlotId::at(column, 0)],
        };
        let scene = Scene {
            happening: &happening,
            has_nepeta: true,
            done: 1.0,
        };
        let port = plots.iter().position(|plot| plot.terrain.is_none());
        let port = PlotId::at(port.unwrap_or(0) as u8, 0);
        ground::paint(&mut canvas, scene, &plots, port);
    }
    canvas.into_rows()
}

/// Gives finished ground what only this world has: land that has thawed where it is warm,
/// or a rock for each plot.
fn finish(canvas: &mut Canvas, world: WorldId, is_warm: impl Fn(PlotId) -> bool) {
    match world {
        WorldId::IceMoon => ice::thaw(canvas, is_warm),
        WorldId::AsteroidBelt => belt::adrift(canvas),
        _ => {}
    }
}

/// One plot alone, as the map has it where it is warm or not, with an owner in this
/// suit.
pub(in crate::game) fn plot_rows(
    size: SpriteSize,
    world: WorldId,
    (plot, is_warm): (Plot, bool),
    suit: Option<Suit>,
) -> Vec<String> {
    let pixels = usize::from(PLOT) * size.factor();
    let mut canvas = Canvas::blank((pixels, pixels), pixels, size, GROUND);
    canvas.land((0, 0), plot, (world, suit, HILLS.len()));
    finish(&mut canvas, world, |_| is_warm);
    canvas.into_rows()
}

/// Painting the parts of the map.
impl Canvas {
    /// Draws the first plots of this world, each in the suit of whoever has it.
    fn settle(&mut self, world: WorldId, plots: &[Plot], suit: impl Fn(&Plot) -> Option<Suit>) {
        for (id, plot) in PlotId::all().zip(plots) {
            let mounds = HILLS.len() - usize::from(id.column() + id.row()) % 2;
            self.land(self.corner(id), *plot, (world, suit(plot), mounds));
        }
    }

    /// Draws the plot of this world whose corner this is, in its owner's suit. Hills
    /// have as many mounds as told.
    fn land(
        &mut self,
        corner: (usize, usize),
        plot: Plot,
        (world, suit, mounds): (WorldId, Option<Suit>, usize),
    ) {
        let places = match world {
            WorldId::AsteroidBelt => ROCKY,
            _ => HILLS,
        };
        // A corner mark shows where each plot begins.
        self.fill(corner, (self.unit, self.unit), MARK);
        match plot.terrain {
            None => {
                self.whole(corner, PORT, None);
                match world {
                    WorldId::Temperate | WorldId::Desert | WorldId::AsteroidBelt => {}
                    WorldId::PenalColony => self.whole(corner, FENCE, None),
                    WorldId::Jungle => self.whole(corner, CREEPERS, None),
                    WorldId::Volcanic => self.whole(corner, CRATER, None),
                    // Nothing glows in this one.
                    WorldId::IceMoon => self.whole(corner, CRATER, Some(MARK)),
                }
            }
            Some(Terrain::Fertile) => match world {
                WorldId::Temperate | WorldId::PenalColony | WorldId::Jungle => self.river(corner),
                WorldId::Desert => self.whole(corner, OASIS, Some(MARK)),
                WorldId::Volcanic => self.whole(corner, SPRINGS, Some(MARK)),
                WorldId::IceMoon => self.whole(corner, VENT, Some(MARK)),
                // Nothing is there.
                WorldId::AsteroidBelt => {}
            },
            Some(Terrain::Flat) => {}
            Some(Terrain::Mixed) => self.mound(corner, places[1]),
            Some(Terrain::Hills) => {
                for within in &places[..mounds] {
                    self.mound(corner, *within);
                }
            }
        }
        if let Some(suit) = suit {
            self.owned(corner, (world, SUIT_INKS[suit as usize]), plot);
        }
    }

    /// Where a plot begins.
    fn corner(&self, id: PlotId) -> (usize, usize) {
        let at = |place: u8| usize::from(place) * self.plot;
        (at(id.column()), at(id.row()))
    }

    /// A place inside the plot at `corner`, given in the rules' pixels.
    fn within(&self, corner: (usize, usize), place: (usize, usize)) -> (usize, usize) {
        (
            corner.0 + self.spread(place.0),
            corner.1 + self.spread(place.1),
        )
    }

    fn mound(&mut self, corner: (usize, usize), place: (usize, usize)) {
        self.stamp(self.within(corner, place), MOUND, Some(MARK));
    }

    /// Stretches the river's art over the whole plot, so it joins the next.
    fn river(&mut self, corner: (usize, usize)) {
        let art: Vec<&[u8]> = RIVER.lines().map(str::as_bytes).collect();
        for y in 0..self.plot {
            for x in 0..self.plot {
                let from = |pixel| pixel * art.len() / self.plot;
                if art[from(y)][from(x)] != CLEAR as u8 {
                    self.pixels[corner.1 + y][corner.0 + x] = MARK;
                }
            }
        }
    }

    /// Draws a sprite as large as a plot in the middle of one.
    fn whole(&mut self, corner: (usize, usize), sprite: &str, ink: Option<char>) {
        let margin = (self.plot - usize::from(PLOT) * self.unit) / 2;
        self.stamp((corner.0 + margin, corner.1 + margin), sprite, ink);
    }

    /// Opens the gate in the wall round the base, half of the way or all of it.
    pub fn open_gate(&mut self, port: PlotId, is_wide: bool) {
        self.whole(self.corner(port), GATE[usize::from(is_wide)], None);
    }

    /// Moves a plot's icon up by the thinnest line there is, into the ground kept
    /// clear round it.
    pub fn lift_icon(&mut self, id: PlotId) {
        let (left, top) = self.within(self.corner(id), (ICON_BACKING, ICON_BACKING));
        let side = ICON_BACKING_SIDE * self.unit;
        for y in top..top + side - self.unit {
            for x in left..left + side {
                self.pixels[y][x] = self.pixels[y + self.unit][x];
            }
        }
    }

    /// Draws an owner's outline in `suit`, and where a human works the job's icon, the
    /// belt's greenhouse for Rations, a mark if they are upgraded, a dot for each unit
    /// produced, a bowl if they had soup, and the sand if they are buried.
    fn owned(&mut self, (x, y): (usize, usize), (world, suit): (WorldId, char), plot: Plot) {
        let (side, unit) = (self.plot, self.unit);
        for edge in [0, side - unit] {
            self.fill((x, y + edge), (side, unit), suit);
            self.fill((x + edge, y), (unit, side), suit);
        }
        let Some(human) = plot.human else {
            return;
        };
        let ink = JOB_INKS[human.job as usize];
        let backing = self.within((x, y), (ICON_BACKING, ICON_BACKING));
        let backed = ICON_BACKING_SIDE * unit;
        self.fill(backing, (backed, backed), GROUND);
        let icon = JOB_ICONS[human.job as usize];
        self.stamp((backing.0 + unit, backing.1 + unit), icon, Some(ink));
        if (world, human.job) == (WorldId::AsteroidBelt, Good::Rations) {
            self.stamp(self.within((x, y), HOUSE), GREENHOUSE, None);
        }
        if human.upgrades > 0 {
            let (left, top) = self.within((x, y), UPGRADE);
            let side = UPGRADE_SIDE * unit;
            self.fill((left, top), (side, side), STEEL);
            for (right, down) in LENSES[usize::from(human.upgrades).min(VISITS)] {
                self.fill((left + right * unit, top + down * unit), (unit, unit), LENS);
            }
        }
        let dots_per_row = (side / unit - 1) / 2;
        for dot in 0..usize::from(plot.produced) {
            let right = unit + 2 * unit * (dot % dots_per_row);
            let up = (3 + 2 * (dot / dots_per_row)) * unit;
            self.fill((x + right, y + side.saturating_sub(up)), (unit, unit), ink);
        }
        if human.had_soup {
            // Where a whisper's bubble would be, which goes over it.
            self.stamp(self.within((x, y), PLACE), BOWL, None);
        }
        if human.is_buried {
            self.stamp(self.within((x, y), SAND), DUNE, None);
        }
    }
}

/// The colour of every letter on a world's map. Each pixel looks its own up from
/// the front, so what covers the most comes first.
pub(in crate::game) fn palette(art: &Art, world: WorldId) -> Vec<(char, Color)> {
    let field = art.field(world);
    let suits = SUIT_INKS.into_iter().zip(&art.suits);
    let jobs = JOB_INKS.into_iter().zip(&art.jobs);
    let upgrade = [(STEEL, art.human.steel), (LENS, art.human.lens)];
    [(GROUND, field.ground.into()), (MARK, field.mark.into())]
        .into_iter()
        .chain(suits.map(|(ink, suit)| (ink, suit.colour.into())))
        .chain(ground::palette(art, world))
        .chain(art::palette(&art.cover))
        .chain(jobs.map(|(ink, job)| (ink, job.colour.into())))
        .chain(art::palette(&art.port))
        .chain(art::palette(&art.dune))
        .chain(art::palette(&art.bowl))
        .chain(art::palette(&upgrade))
        .collect()
}

fn spawn(mut commands: Commands) {
    // The first layout draws it.
    commands.spawn((Map::default(), PixelBlock::default(), Transform::default()));
}

/// Draws the map again when its size, a plot or a scene on it changes.
pub(in crate::game) fn draw_map(
    play: Res<Play>,
    (screen, art): (Res<Screen>, Res<Art>),
    mut maps: Query<(&mut Map, &mut PixelBlock, &mut Transform)>,
) {
    let colony = &play.view().colony;
    let scene = scenes::scene(&play);
    let step = ground::step(scene);
    for (mut shown, mut map, mut transform) in &mut maps {
        let is_stale = screen.is_changed() || shown.0 != colony.plots || shown.1 != step;
        if let (true, Some(layout)) = (is_stale, screen.0) {
            shown.0.clone_from(&colony.plots);
            shown.1 = step;
            map.palette = palette(&art, colony.world);
            let mut canvas = painted(
                &layout,
                colony.world,
                &ground::plots(scene, colony),
                colony.cats,
            );
            let production = &play.rules().production;
            let is_warm = |id| colony.is_warm(id, production);
            finish(&mut canvas, colony.world, is_warm);
            if let Some(scene) = scene {
                ground::paint(&mut canvas, scene, &colony.plots, colony.port);
            }
            map.rows = canvas.into_rows();
            let size = (usize::from(layout.world.width), map.rows.len());
            let aside = f32::from(ground::sway(scene)) * layout.scaled(1.0).round();
            *transform = layout.place((aside, 0.0), size, 0.0);
        }
    }
}

pub(in crate::game) fn install(app: &mut App) {
    app.add_systems(Startup, spawn);
}
