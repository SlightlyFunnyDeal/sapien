//! The large face of a cat or a human, one at a time. It blinks now and then, and
//! a cat's mouth opens when its race's voice calls.

use std::time::Duration;

use bevy_app::{App, Startup};
use bevy_ecs::prelude::{Commands, Component, Local, MessageReader, Res, Single, With};
use bevy_time::Time;
use bevy_transform::components::Transform;
use plurimus::ratatui_core::style::Color;
use plurimus::sprite::PixelBlock;

use super::art::{self, Art, CROWN, human_palette};
use super::canvas::Canvas;
use super::cue::{Cue, Effect};
use super::layout::{Layout, OVERLAY, PLOT, Screen};
use super::letters;
use super::menu::Menu;
use super::overlay::Boxed;
use super::play::Play;
use super::sprite::{self, CLEAR, SpriteSize};
use super::{summary, title};
use crate::sim::{Cat, Race};

/// The faces, by race in the rules' order. A file has its pictures one after the
/// other: the head, shut eyes, an open mouth, and the head with its ears back.
/// The two in the middle go over a head, and are clear where it shows.
pub(in crate::game) const FACES: [&str; 9] = [
    include_str!("../../assets/sprites/faces/orange.txt"),
    include_str!("../../assets/sprites/faces/siamese.txt"),
    include_str!("../../assets/sprites/faces/maine_coon.txt"),
    include_str!("../../assets/sprites/faces/void.txt"),
    include_str!("../../assets/sprites/faces/tuxedo.txt"),
    include_str!("../../assets/sprites/faces/calico.txt"),
    include_str!("../../assets/sprites/faces/sphynx.txt"),
    include_str!("../../assets/sprites/faces/persian.txt"),
    include_str!("../../assets/sprites/faces/stray.txt"),
];

/// A human after The Vet, who has only a head and shut eyes.
pub(in crate::game) const HUMAN: &str = include_str!("../../assets/sprites/faces/human.txt");

/// The first row of a head that shut eyes go over, and an open mouth.
pub(in crate::game) const EYES: usize = 20;
pub(in crate::game) const MOUTH: usize = 28;

/// The side of a head.
const HEAD: usize = 48;

/// The side of a picture with its frame, and where in it the face is. A large
/// window shows it at twice that.
pub(in crate::game) const SIDE: usize = 52;
const WITHIN: (usize, usize) = (2, 3);

/// What the frame and its inside are drawn in. Every part of a face has a small
/// letter or a digit.
const EDGE: char = 'E';
const INSIDE: char = 'I';

/// How long a face looks on between two blinks, how long one takes, how long its
/// mouth stays open for a call, and how long a Siamese takes to open and shut it.
const AWAKE: Duration = Duration::from_millis(3850);
const BLINK: Duration = Duration::from_millis(150);
const CALL: Duration = Duration::from_millis(300);
const CHATTER: Duration = Duration::from_millis(300);

/// Who has a face.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::game) enum Who {
    Cat(Cat),
    Human,
}

impl Who {
    /// The colours of their parts. A human looks as the first in the Depot does.
    pub fn palette(self, art: &Art) -> Vec<(char, Color)> {
        match self {
            Self::Cat(cat) => art.cat_palette(cat),
            Self::Human => human_palette(art, 0, None, 1),
        }
    }

    /// The colour that is theirs: a trader's suit, or what humans wear.
    pub fn colour(self, art: &Art) -> Color {
        match self {
            Self::Cat(cat) => art.suit(cat.suit).colour.into(),
            Self::Human => art.human.overalls.into(),
        }
    }
}

/// A face as somebody wears it. Only a cat's ears go back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::game) struct Face {
    pub who: Who,
    pub are_ears_back: bool,
}

/// What the face does now.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(in crate::game) struct Looks {
    is_shut: bool,
    is_speaking: bool,
}

/// A face, and where and how it hangs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::game) struct Hung {
    pub face: Face,
    /// The top left of the picture in the world view.
    pub at: (f32, f32),
    pub z: f32,
    /// The frame's colour and what is behind the face, unless something else is its
    /// frame.
    pub frame: Option<(Color, Color)>,
    pub is_crowned: bool,
}

/// The sprite of the face.
#[derive(Component, Debug)]
pub(in crate::game) struct Portrait;

fn spawn(mut commands: Commands) {
    let sprite = (PixelBlock::default(), Transform::default(), OVERLAY);
    commands.spawn((Portrait, sprite));
}

impl Face {
    /// Their face when nothing is wrong.
    pub const fn of(who: Who) -> Self {
        Self {
            who,
            are_ears_back: false,
        }
    }

    fn pictures(self) -> impl Iterator<Item = &'static str> {
        let file = match self.who {
            Who::Cat(cat) => FACES[cat.race as usize],
            Who::Human => HUMAN,
        };
        file.split("\n\n")
    }

    const fn race(self) -> Option<Race> {
        match self.who {
            Who::Cat(cat) => Some(cat.race),
            Who::Human => None,
        }
    }
}

impl Hung {
    fn rows(&self, looks: Looks, size: SpriteSize) -> Vec<String> {
        let mut canvas = Canvas::blank((SIDE, SIDE), PLOT.into(), SpriteSize::Full, EDGE);
        canvas.fill((1, 1), (SIDE - 2, SIDE - 2), INSIDE);
        let pictures: Vec<_> = self.face.pictures().collect();
        let mut lay = |picture: usize, down: usize| {
            canvas.stamp((WITHIN.0, WITHIN.1 + down), pictures[picture], None);
        };
        lay(if self.face.are_ears_back { 3 } else { 0 }, 0);
        if looks.is_shut {
            lay(1, EYES);
        }
        if looks.is_speaking {
            lay(2, MOUTH);
        }
        if self.is_crowned {
            // Its last row is over the first of the head, half way between the ears.
            let middle = |row: &str| row[HEAD / 2..].starts_with(CLEAR);
            let bare = pictures[0].lines().take_while(|row| middle(row)).count();
            let rows: Vec<String> = CROWN.to_uppercase().lines().map(String::from).collect();
            let rows = letters::enlarged(&rows, 2);
            let (width, height) = sprite::size(&rows);
            let left = WITHIN.0 + (HEAD - width) / 2;
            let top = (WITHIN.1 + bare + 1).saturating_sub(height);
            canvas.paint((left, top), &rows, None);
        }
        letters::enlarged(&canvas.into_rows(), size.factor())
    }

    fn palette(&self, art: &Art) -> Vec<(char, Color)> {
        // A letter without a colour is clear. The commonest come first, as every
        // pixel is looked up in every frame.
        let frame = self.frame.into_iter();
        let mut palette: Vec<_> = frame
            .flat_map(|(edge, inside)| [(INSIDE, inside), (EDGE, edge)])
            .collect();
        palette.extend(self.face.who.palette(art));
        let crown = art::palette(&art.summary.crown).into_iter();
        palette.extend(crown.map(|(part, colour)| (part.to_ascii_uppercase(), colour)));
        palette
    }
}

/// How long a face has been up, and how much longer its mouth is open.
#[derive(Debug, Default)]
pub(in crate::game) struct Life {
    up: Duration,
    speaks: Duration,
}

impl Life {
    /// What the face does after `delta` more of it.
    fn pass(&mut self, delta: Duration, face: Option<Face>, is_called: bool) -> Looks {
        self.up += delta;
        self.speaks = self.speaks.saturating_sub(delta);
        if is_called {
            self.speaks = CALL;
        }
        let into = |every: Duration| self.up.as_millis() % every.as_millis();
        let chatters = face.and_then(Face::race) == Some(Race::Siamese);
        Looks {
            is_shut: into(AWAKE + BLINK) >= AWAKE.as_millis(),
            is_speaking: !self.speaks.is_zero()
                || chatters && into(CHATTER) < CHATTER.as_millis() / 2,
        }
    }
}

/// What was last drawn: the picture changes only when one of these does.
type Drawn = Option<(Layout, Hung, Looks)>;

/// Hangs whoever's face there is now, and lets it blink and speak. It is that of
/// the screen, or of the box over it.
pub(in crate::game) fn draw(
    (menu, play, boxed): (Res<Menu>, Res<Play>, Single<&Boxed>),
    (art, screen, time): (Res<Art>, Res<Screen>, Res<Time>),
    mut cues: MessageReader<Cue>,
    (mut life, mut drawn): (Local<Life>, Local<Drawn>),
    sprite: Single<(&mut PixelBlock, &mut Transform), With<Portrait>>,
) {
    let hung = screen.0.and_then(|layout| {
        let hung = match *menu {
            Menu::Playing => boxed.0.or_else(|| summary::hung(&play, &art, &layout)),
            menu => title::hung(menu, &art, &layout),
        };
        Some((layout, hung?))
    });
    let face = hung.map(|(_, hung)| hung.face);
    let mut delta = time.delta();
    if face != drawn.map(|(_, hung, _)| hung.face) {
        // Another one starts with its eyes open.
        (*life, delta) = (Life::default(), Duration::ZERO);
    }
    let call = face.and_then(Face::race).map(Effect::Call);
    let calls = cues.read().filter(|cue| Some(cue.effect) == call).count();
    let looks = life.pass(delta, face, calls > 0);
    let now = hung.map(|(layout, hung)| (layout, hung, looks));
    if *drawn == now {
        return;
    }
    *drawn = now;
    let (mut sprite, mut transform) = sprite.into_inner();
    let Some((layout, hung, looks)) = now else {
        sprite.rows.clear();
        return;
    };
    sprite.rows = hung.rows(looks, layout.sprites());
    sprite.palette = hung.palette(&art);
    *transform = layout.place(hung.at, sprite::size(&sprite.rows), hung.z);
}

pub(in crate::game) fn install(app: &mut App) {
    app.add_systems(Startup, spawn);
}
