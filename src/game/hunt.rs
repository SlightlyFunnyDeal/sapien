//! The humans who are loose in an uprising, and what a pounce leaves on the map:
//! a puff of dust, and then a tin.

use bevy_app::{App, Startup};
use bevy_ecs::prelude::{Commands, Component, DetectChangesMut, Query, Res, ResMut, Resource};
use bevy_transform::components::Transform;
use plurimus::sprite::PixelBlock;

use super::art::{self, Art, HUMAN_OUTSIDE, PUFF, TIN, human_palette};
use super::layout::Screen;
use super::play::{Play, pixels};
use super::walkers::{CAT_Z, Stride, standing, turn};
use crate::sim::{Event, PlotId};

/// How many ticks after a pounce its dust has settled, and a tin is taken away.
const PUFF_TICKS: u64 = 8;
const TIN_TICKS: u64 = 28;
/// The most marks that show at once.
const MARKS: usize = 6;
/// The dust hides who pounced, and everyone runs over a tin.
const PUFF_Z: f32 = CAT_Z + 1.0;
const TIN_Z: f32 = 1.2;

/// The human who left this plot.
#[derive(Component, Debug)]
pub(in crate::game) struct Runner(PlotId);

/// What a pounce left.
#[derive(Debug, Clone, Copy)]
struct Mark {
    /// Where, in the rules' pixels.
    at: (f32, f32),
    since: u64,
    has_tin: bool,
}

/// The last few of them, newest first.
#[derive(Resource, Debug, Default)]
pub(in crate::game) struct Marks(Vec<Mark>);

/// The sprite of one of them.
#[derive(Component, Debug)]
pub(in crate::game) struct MarkSprite(usize);

fn spawn(mut commands: Commands, art: Res<Art>) {
    let body = || {
        (
            Stride::default(),
            PixelBlock::default(),
            Transform::default(),
        )
    };
    for plot in PlotId::all() {
        commands.spawn((Runner(plot), body()));
    }
    for index in 0..MARKS {
        let mut body = body();
        body.1.palette = art::palette(&art.hunt);
        commands.spawn((MarkSprite(index), body));
    }
}

/// Draws whoever is loose, each as they looked at work.
pub(in crate::game) fn draw_runners(
    (play, art, screen): (Res<Play>, Res<Art>, Res<Screen>),
    mut runners: Query<(&Runner, &mut Stride, &mut PixelBlock, &mut Transform)>,
) {
    let Some(layout) = screen.0 else {
        return;
    };
    let loose = play.loose();
    let cat = play.walker().map_or(0.0, |walker| walker.feet.1);
    for (runner, mut stride, mut sprite, mut transform) in &mut runners {
        let human = loose.iter().find(|(human, ..)| human.from == runner.0);
        let Some((human, feet, step)) = human else {
            stride.hide(&mut sprite);
            continue;
        };
        if !stride.is_shown() {
            let (job, upgrades) = (Some(human.worker.job), human.worker.upgrades);
            sprite.palette = human_palette(&art, play.faces().on(runner.0), job, upgrades);
        }
        let now = (layout.sprites(), play.view().tick);
        if let Some(rows) = stride.rows(HUMAN_OUTSIDE, now, human.way.is_some()) {
            sprite.rows = rows;
        }
        // Drawn facing right.
        turn(&mut sprite, -*step as f32);
        // Whoever stands lower is in front, and the plot decides between equals.
        let depth = (feet.1 - cat) / 1000.0 + f32::from(runner.0.0) / 1_000_000.0;
        transform.set_if_neq(standing(*feet, &sprite, CAT_Z + depth, &layout));
    }
}

/// Takes down where this frame's pounces landed, and forgets the old ones.
pub(in crate::game) fn mark(play: Res<Play>, mut marks: ResMut<Marks>) {
    let now = play.ticks();
    for event in play.events() {
        let (at, has_tin) = match event {
            Event::Caught { at, .. } => (*at, true),
            Event::Missed { at, .. } => (*at, false),
            _ => continue,
        };
        let mark = Mark {
            at: pixels(at),
            since: now,
            has_tin,
        };
        marks.0.insert(0, mark);
    }
    if !marks.0.is_empty() {
        marks.0.retain(|mark| mark.sprite(now).is_some());
        marks.0.truncate(MARKS);
    }
}

impl Mark {
    /// What shows of it `now` and how far in front, if anything still does.
    const fn sprite(self, now: u64) -> Option<(&'static str, f32)> {
        match now.saturating_sub(self.since) {
            ..PUFF_TICKS => Some((PUFF, PUFF_Z)),
            ..TIN_TICKS if self.has_tin => Some((TIN, TIN_Z)),
            _ => None,
        }
    }
}

pub(in crate::game) fn draw_marks(
    (play, marks, screen): (Res<Play>, Res<Marks>, Res<Screen>),
    mut sprites: Query<(&MarkSprite, &mut Stride, &mut PixelBlock, &mut Transform)>,
) {
    let Some(layout) = screen.0 else {
        return;
    };
    let now = play.ticks();
    for (MarkSprite(index), mut stride, mut sprite, mut transform) in &mut sprites {
        let mark = marks.0.get(*index);
        let Some((mark, (art, z))) = mark.and_then(|mark| Some((mark, mark.sprite(now)?))) else {
            stride.hide(&mut sprite);
            continue;
        };
        if let Some(rows) = stride.rows([art; 2], (layout.sprites(), 0), false) {
            sprite.rows = rows;
        }
        transform.set_if_neq(standing(mark.at, &sprite, z, &layout));
    }
}

pub(in crate::game) fn install(app: &mut App) {
    app.init_resource::<Marks>();
    app.add_systems(Startup, spawn);
}
