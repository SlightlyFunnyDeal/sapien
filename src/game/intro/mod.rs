//! How the cats came to run things, told before the title: ten pictures with a line
//! each. `story` has the lines and how fast they are told, `scenes` the pictures, and
//! `stage` what those are put together from.

mod props;
mod scenes;
mod stage;
mod story;
#[cfg(test)]
mod tests;

use std::time::Duration;

use bevy_app::{App, Startup};
use bevy_ecs::prelude::{
    Commands, Component, Entity, IntoScheduleConfigs, Local, MessageReader, Res, ResMut, Resource,
    Single, With,
};
use bevy_time::Time;
use bevy_transform::components::Transform;
use plurimus::bevy_input::keyboard::{KeyCode, KeyboardInput};
use plurimus::sprite::PixelBlock;
use plurimus::widget::{UiArea, UiWidget};

use self::stage::{Signs, Stage};
use self::story::{SCENES, Scene, Shot};
use super::art::Art;
use super::cue::{Effect, Tune};
use super::hud::{self, NOWHERE, TextCamera};
use super::input::is_choice;
use super::layout::{Layout, MENU, Screen};
use super::menu::Menu;
use super::paint::Paint;
use super::pause::Open;
use super::sketch::Sketch;
use super::sprite;
use super::summary::corner;
use crate::sim::WorldId;

/// How many letters are typed for each sound of it.
const TAP: usize = 4;
/// How long the title is left alone before the intro comes again.
const IDLE: Duration = Duration::from_secs(60);

/// Where the intro is, and whether it is due.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(in crate::game) struct Intro {
    /// Whether it has yet to be seen. Never without a shelf, as in the tests.
    pub is_due: bool,
    scene: usize,
    elapsed: Duration,
    /// Where it leads.
    back: Menu,
    /// For how long nobody has touched the title.
    idle: Duration,
}

/// How far it is, as far as that can be heard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::game) struct Told {
    pub shot: Shot,
    pub step: usize,
    pub taps: usize,
}

impl Told {
    /// What the last step of its scene sounds like.
    pub fn effect(self) -> Option<Effect> {
        self.shot.effect(self.step)
    }
}

impl Intro {
    /// Starts it from the beginning, to lead `back` when it is over.
    pub fn begin(&mut self, back: Menu) -> Menu {
        *self = Self {
            is_due: self.is_due,
            back,
            ..Self::default()
        };
        Menu::Intro
    }

    /// Counts it as seen, and returns where it leads.
    fn end(&mut self) -> Menu {
        self.is_due = false;
        self.back
    }

    fn scene(&self) -> &'static Scene {
        &SCENES[self.scene]
    }

    /// The line under the picture, and how many of its letters are there.
    pub fn line(&self) -> (&'static str, usize) {
        let scene = self.scene();
        (scene.line, scene.typed(self.elapsed))
    }

    pub fn told(&self) -> Told {
        Told {
            shot: self.scene().shot,
            step: self.scene().step(self.elapsed),
            taps: self.line().1 / TAP,
        }
    }

    /// What hums meanwhile.
    pub fn tune(&self) -> Tune {
        self.scene().shot.tune()
    }

    /// Goes on to the next scene, or to where it leads after the last.
    fn next(&mut self) -> Menu {
        if self.scene + 1 == SCENES.len() {
            return self.end();
        }
        (self.scene, self.elapsed) = (self.scene + 1, Duration::ZERO);
        Menu::Intro
    }

    /// The screen after a key: Space or Enter shows the rest of a scene and then goes on,
    /// and Esc leaves.
    pub fn press(&mut self, key: KeyCode) -> Menu {
        let done = self.scene().done();
        match key {
            KeyCode::Escape => self.end(),
            _ if is_choice(key) && self.elapsed < done => {
                self.elapsed = done;
                Menu::Intro
            }
            _ if is_choice(key) => self.next(),
            _ => Menu::Intro,
        }
    }
}

/// Tells it on, and starts it once nobody has touched the title for a while. A window that
/// is too small holds it.
pub(in crate::game) fn tell(
    (time, screen, open): (Res<Time>, Res<Screen>, Res<Open>),
    mut keys: MessageReader<KeyboardInput>,
    (mut menu, mut intro): (ResMut<Menu>, ResMut<Intro>),
) {
    let is_touched = keys.read().count() > 0;
    if *menu == Menu::Intro {
        if screen.0.is_some() {
            intro.elapsed += time.delta();
        }
        if intro.elapsed >= intro.scene().lasts() {
            *menu = intro.next();
        }
        return;
    }
    let is_waiting = matches!(*menu, Menu::Title(_)) && *open == Open::Nothing;
    if is_touched || !is_waiting || screen.0.is_none() {
        intro.idle = Duration::ZERO;
        return;
    }
    intro.idle += time.delta();
    if intro.idle >= IDLE {
        *menu = intro.begin(*menu);
    }
}

/// The picture, and its words in a small window.
#[derive(Component, Debug)]
pub(in crate::game) struct Picture;

fn spawn(mut commands: Commands, camera: Single<Entity, With<TextCamera>>) {
    let sprite = (PixelBlock::default(), Transform::default(), MENU);
    commands.spawn((Picture, hud::unwritten(*camera), sprite));
}

/// A stage with nothing on it yet, for a window laid out like this.
fn staged<'a>(layout: &Layout, art: &'a Art, paint: &'a mut Paint) -> Stage<'a> {
    let (across, down) = corner(layout);
    Stage {
        sketch: Sketch {
            art,
            world: WorldId::default(),
            size: layout.sprites(),
            paint,
            corner: (across as usize, down as usize),
        },
        view: layout.pixels(),
        signs: Vec::new(),
    }
}

/// Draws the scene again whenever something has happened in it.
pub(in crate::game) fn draw(
    (menu, intro): (Res<Menu>, Res<Intro>),
    (art, screen): (Res<Art>, Res<Screen>),
    mut drawn: Local<Option<(Layout, Shot, usize)>>,
    picture: Single<(&mut PixelBlock, &mut Transform, &mut UiWidget, &mut UiArea), With<Picture>>,
) {
    let layout = screen.0.filter(|_| *menu == Menu::Intro);
    let Told { shot, step, .. } = intro.told();
    let now = layout.map(|layout| (layout, shot, step));
    if *drawn == now {
        return;
    }
    *drawn = now;
    let (mut sprite, mut transform, mut widget, mut area) = picture.into_inner();
    let Some((layout, shot, step)) = now else {
        sprite.rows.clear();
        *area = UiArea::Fixed(NOWHERE);
        return;
    };
    let mut paint = Paint::new(layout.pixels(), art.menu.space.into());
    let mut stage = staged(&layout, &art, &mut paint);
    stage.draw(shot, step);
    let signs = stage.signs;
    (sprite.rows, sprite.palette) = paint.into_sprite();
    *transform = layout.place((0.0, 0.0), sprite::size(&sprite.rows), 0.0);
    *area = UiArea::Fixed(if signs.is_empty() {
        NOWHERE
    } else {
        layout.world
    });
    *widget = UiWidget::new(Signs(signs));
}

pub(in crate::game) fn install(app: &mut App) {
    app.init_resource::<Intro>();
    app.add_systems(Startup, spawn.after(hud::spawn));
}
