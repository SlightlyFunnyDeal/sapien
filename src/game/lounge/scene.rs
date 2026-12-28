//! The room itself: the code or a clock over four cushions, a cat on each that somebody
//! has, and the human who sees to it.

use bevy_ecs::prelude::{Commands, Component, Local, Query, Res};
use bevy_transform::components::Transform;
use plurimus::ratatui_core::style::Color;
use plurimus::sprite::PixelBlock;

use super::{Now, Scene};
use crate::game::art::{
    Art, BRUSH, CAT_ASLEEP, CAT_WALK, CUSHION, FAN, FISH, HUMAN_SERVE, HUMAN_WALK, Rgb, TRAY,
    human_palette, palette,
};
use crate::game::layout::{Layout, MENU};
use crate::game::letters::{self, INK};
use crate::game::sprite;
use crate::game::title::in_view;
use crate::host::{Sitter, Waiting};
use crate::sim::{SEATS, VIEW_WIDTH};

/// How far down the smallest view the code or the clock is, and the room, in its pixels.
const CODE_TOP: [f32; 2] = [8.0, 4.0];
const ROOM_TOP: [f32; 2] = [21.0, 17.0];
/// How many times as large as other letters the code is, as it is read out to others.
const LARGE: usize = 2;
/// How wide the room of one seat is, in the smallest view's pixels.
pub(super) const WIDTH: f32 = VIEW_WIDTH as f32 / SEATS as f32;

/// How far the middle of a cat's head is from its left, lying or standing.
const HEAD: f32 = 3.0;

/// How many moves a cat stays awake for, and how many of those it sleeps.
const AWAKE: u64 = 10;
const NAPS: u64 = 2;

/// A sprite of the room.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::game) enum Picture {
    /// The code, or among strangers the time that is left.
    Code,
    Cushion(usize),
    Human(usize),
    Cat(usize),
    /// What a human holds.
    Prop(usize),
}

impl Picture {
    fn all() -> impl Iterator<Item = Self> {
        let seat = |at| {
            [
                Self::Cushion(at),
                Self::Human(at),
                Self::Cat(at),
                Self::Prop(at),
            ]
        };
        (0..SEATS).flat_map(seat).chain([Self::Code])
    }

    /// Which is in front of which.
    const fn z(self) -> f32 {
        match self {
            Self::Code | Self::Cushion(_) => 1.0,
            Self::Human(_) => 1.5,
            Self::Cat(_) => 2.0,
            Self::Prop(_) => 3.0,
        }
    }
}

/// What the human at each seat holds, in two moves, and where its top left goes. The
/// last seat's human stands on the other side of the cushion.
const PROPS: [([&str; 2], (f32, f32)); SEATS] = [
    (FAN, (10.0, 1.0)),
    (TRAY, (7.0, 5.0)),
    (FISH, (10.0, 1.0)),
    (BRUSH, (14.0, 4.0)),
];

/// A sprite's rows, its colours, and where its top left goes in the smallest view's
/// pixels.
type Drawn = (Vec<String>, Vec<(char, Color)>, (f32, f32));

pub(super) fn spawn(mut commands: Commands) {
    for picture in Picture::all() {
        commands.spawn((picture, PixelBlock::default(), Transform::default(), MENU));
    }
}

/// Draws the room while people wait in it.
pub(super) fn draw(
    (now, art): (Now, Res<Art>),
    mut drawn: Local<Option<Scene>>,
    mut pictures: Query<(&Picture, &mut PixelBlock, &mut Transform)>,
) {
    let scene = now.scene();
    if *drawn == scene {
        return;
    }
    for (picture, mut sprite, mut transform) in &mut pictures {
        let picked = scene
            .as_ref()
            .map(|scene| (scene, scene.picture(*picture, &art)));
        let Some((scene, (rows, palette, at))) = picked else {
            sprite.rows.clear();
            continue;
        };
        let size = sprite::size(&rows);
        *transform = scene
            .layout
            .place(in_view(&scene.layout, at), size, picture.z());
        (sprite.rows, sprite.palette) = (rows, palette);
    }
    *drawn = scene;
}

/// The colours of a cushion in this one.
pub(in crate::game) fn cushion(art: &Art, colour: Rgb) -> Vec<(char, Color)> {
    let mut palette = palette(&art.lounge);
    palette.extend([('s', colour.into()), ('u', colour.shaded().into())]);
    palette
}

/// Where something in a seat's part of the room is along the smallest view, and how far
/// down the room.
const fn within(at: usize, (x, y): (f32, f32)) -> (f32, f32) {
    (WIDTH * at as f32 + x, y)
}

/// Where a cat lies on its cushion, or stands once it is ready, in its seat's part of the
/// room.
const fn lies(at: usize, is_ready: bool) -> (f32, f32) {
    match (is_ready, at == SEATS - 1) {
        (true, false) => (20.0, 1.0),
        (true, true) => (8.0, 1.0),
        (false, false) => (13.0, 6.0),
        (false, true) => (3.0, 6.0),
    }
}

/// Sprites are shown halved or as drawn, and what is only in this room is placed by which
/// of the two it is.
pub(super) fn below(layout: &Layout, tops: [f32; 2], (x, y): (f32, f32)) -> (f32, f32) {
    (x, tops[layout.sprites().factor() - 1] + y)
}

/// The middle over the head of the cat on this cushion, in pixels as drawn.
pub(in crate::game) fn over(layout: &Layout, room: &Waiting, at: usize) -> (f32, f32) {
    let is_ready = room.people.get(at).is_some_and(|sitter| sitter.is_ready);
    let (left, top) = lies(at, is_ready);
    let (x, y) = within(at, (left + HEAD, top));
    in_view(layout, below(layout, ROOM_TOP, (x, y)))
}

impl Scene {
    fn picture(&self, picture: Picture, art: &Art) -> Drawn {
        match picture {
            Picture::Code => self.code(art),
            Picture::Cushion(at) => self.cushion(at, art),
            Picture::Human(at) => self.human(at, art),
            Picture::Cat(at) => self
                .sitter(at)
                .map_or_else(Drawn::default, |sitter| self.cat(at, *sitter, art)),
            Picture::Prop(at) => self.prop(at, art),
        }
    }

    /// Who has a seat, if somebody does.
    pub(super) fn sitter(&self, at: usize) -> Option<&Sitter> {
        self.room.people.get(at)
    }

    /// Whether the human at a seat has a cat to see to.
    fn is_served(&self, at: usize) -> bool {
        self.sitter(at).is_some_and(|sitter| !sitter.is_ready)
    }

    /// Where something in a seat's part of the room goes.
    fn seat(&self, at: usize, place: (f32, f32)) -> (f32, f32) {
        below(&self.layout, ROOM_TOP, within(at, place))
    }

    fn code(&self, art: &Art) -> Drawn {
        let rows = letters::rows(&match self.room.clock {
            Some(left) => format!("{}:{:02}", left / 60, left % 60),
            None => self.room.code.to_string(),
        });
        let width = (rows[0].len() * LARGE) as f32;
        let factor = self.layout.sprites().factor();
        (
            letters::enlarged(&rows, LARGE * factor),
            vec![(INK, art.menu.title.into())],
            below(
                &self.layout,
                CODE_TOP,
                ((VIEW_WIDTH as f32 - width) / 2.0, 0.0),
            ),
        )
    }

    /// The rows of `art` for a seat, turned round for the last one, and where they go
    /// when `left` is their place at the others.
    fn turned(&self, at: usize, art: &str, (left, top): (f32, f32)) -> (Vec<String>, (f32, f32)) {
        let size = self.layout.sprites();
        let mut rows = size.rows(art);
        if at < SEATS - 1 {
            return (rows, self.seat(at, (left, top)));
        }
        rows = sprite::mirrored(&rows);
        let width = (rows[0].len() / size.factor()) as f32;
        (rows, self.seat(at, (WIDTH - left - width, top)))
    }

    /// In the colour of its trader's suit, and grey while it is free.
    fn cushion(&self, at: usize, art: &Art) -> Drawn {
        let suit = self
            .sitter(at)
            .map(|sitter| art.suit(sitter.cat.suit).colour);
        let (rows, place) = self.turned(at, CUSHION, (11.0, 12.0));
        (
            rows,
            cushion(art, suit.unwrap_or(art.human.overalls)),
            place,
        )
    }

    /// At work, or standing by.
    fn human(&self, at: usize, art: &Art) -> Drawn {
        let pose = if self.is_served(at) {
            HUMAN_SERVE
        } else {
            HUMAN_WALK[0]
        };
        let (rows, place) = self.turned(at, pose, (1.0, 4.0));
        (rows, human_palette(art, at, None, 0), place)
    }

    /// On its cushion: lying there without its suit, or up and in it once it is ready.
    fn cat(&self, at: usize, sitter: Sitter, art: &Art) -> Drawn {
        let size = self.layout.sprites();
        let mut palette = art.cat_palette(sitter.cat);
        let place = self.seat(at, lies(at, sitter.is_ready));
        if sitter.is_ready {
            return (size.rows(CAT_WALK[0]), palette, place);
        }
        // Each at its own time.
        let beat = self.beat + 7 * at as u64;
        if (beat / AWAKE).is_multiple_of(NAPS + 1) {
            // Eyes that are shut are as dark as boots, and nobody lies there in those.
            let eyes = palette.iter().find(|(part, _)| *part == 'e');
            let open = eyes.map(|(_, colour)| ('k', *colour));
            palette.retain(|(part, _)| *part != 'k');
            palette.extend(open);
        }
        let breath = CAT_ASLEEP[(beat / 2 % 2) as usize];
        (size.rows(breath), palette, place)
    }

    fn prop(&self, at: usize, art: &Art) -> Drawn {
        if !self.is_served(at) {
            return Drawn::default();
        }
        let (moves, place) = PROPS[at];
        let rows = moves[((self.beat + at as u64) % 2) as usize];
        let rows = self.layout.sprites().rows(rows);
        (rows, palette(&art.lounge), self.seat(at, place))
    }
}
