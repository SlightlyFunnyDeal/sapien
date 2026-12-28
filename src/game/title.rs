//! What the screens before a game show: the name in our letters filling in over
//! deep space and the parade under it, then a row of suits and a grid of races to
//! choose from.

use bevy_app::{App, Startup};
use bevy_ecs::prelude::{Commands, Component, Local, Query, Res};
use bevy_transform::components::Transform;
use plurimus::ratatui_core::style::Color;
use plurimus::sprite::PixelBlock;

use super::art::{self, Art, CAT_POUNCE, CAT_WALK, HUMAN_CARRY, HUMAN_WALK, human_palette};
use super::canvas::Canvas;
use super::layout::{Layout, MENU, Screen};
use super::letters::{self, INK};
use super::lounge::Line;
use super::menu::{Menu, Shown};
use super::parade::{self, Walker};
use super::pause::Open;
use super::portrait::{Face, Hung, SIDE, Who};
use super::sprite::{self, CLEAR};
use super::summary::corner;
use crate::sim::{Cat, Good, Race, Suit, VIEW_WIDTH};

/// How many ticks the title's letters take to fill in.
pub(in crate::game) const FILL: u64 = 40;
/// What deep space and its stars are painted in.
const SPACE: char = 's';
const STAR: char = 'o';
/// What the game is called, and what the cats call a human on paper.
pub(in crate::game) const NAME: &str = "S.A.P.I.E.N.";
/// How many times as large as other letters the title has it.
const LARGE: usize = 2;

/// Where the face of the race in the box hangs, right of the cats.
const FACE: (f32, f32) = (88.0, 9.0);

/// A sprite of the screens before a game.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::game) enum Picture {
    Backdrop,
    /// The game's name, or that of the race that would be chosen.
    Heading,
    /// The box round what would be chosen.
    Frame,
    /// One of the parade, or a cat for a suit or a race.
    Figure(usize),
    /// What the parade carries.
    Prop(usize),
}

/// A sprite's rows, colours, and where its top left goes in the smallest
/// view's pixels.
type Drawn = (Vec<String>, Vec<(char, Color)>, (f32, f32));

/// What the screen is drawn from.
struct Scene<'a> {
    menu: Menu,
    ticks: u64,
    layout: Layout,
    art: &'a Art,
}

fn spawn(mut commands: Commands) {
    let mut pictures = vec![
        Picture::Backdrop,
        Picture::Heading,
        Picture::Frame,
        Picture::Prop(0),
        Picture::Prop(1),
    ];
    pictures.extend((0..Race::ALL.len()).map(Picture::Figure));
    for picture in pictures {
        commands.spawn((picture, PixelBlock::default(), Transform::default(), MENU));
    }
}

/// Draws the title, or a choice, while one is up.
pub(in crate::game) fn draw(
    (menu, shown, open): (Res<Menu>, Res<Shown>, Res<Open>),
    (art, screen): (Res<Art>, Res<Screen>),
    mut painted: Local<Option<(Layout, Menu, u64)>>,
    mut pictures: Query<(&Picture, &mut PixelBlock, &mut Transform)>,
) {
    let layout = screen
        .0
        .filter(|_| !matches!(*menu, Menu::Intro | Menu::Playing));
    let ticks = shown.ticks();
    let is_title = matches!(*menu, Menu::Title(_));
    // Only the parade moves once the name has filled in, and the stars over a waiting room
    // are the same whatever goes on in it.
    let now = layout.map(|layout| match *menu {
        Menu::Lounge(..) => (layout, Menu::Lounge(Line::default(), Cat::default()), 0),
        menu => (layout, menu, ticks.min(FILL)),
    });
    let repaint = *painted != now;
    *painted = now;
    for (picture, mut sprite, mut transform) in &mut pictures {
        let Some(layout) = layout else {
            if !sprite.rows.is_empty() {
                sprite.rows.clear();
            }
            continue;
        };
        let is_parade = is_title && matches!(picture, Picture::Figure(_) | Picture::Prop(_));
        if !repaint && !is_parade {
            continue;
        }
        let scene = Scene {
            menu: *menu,
            ticks,
            layout,
            art: &art,
        };
        // A box over the title would hide all of the parade but the heads.
        let is_hidden = is_parade && matches!(*open, Open::Settings(_) | Open::Online(_));
        let drawn = if is_hidden {
            None
        } else {
            scene.draw(*picture)
        };
        let (rows, palette, at) = drawn.unwrap_or_default();
        if sprite.rows != rows {
            sprite.rows = rows;
        }
        if sprite.palette != palette {
            sprite.palette = palette;
        }
        let z = match picture {
            Picture::Backdrop => 0.0,
            Picture::Figure(_) => 2.0,
            Picture::Prop(_) => 3.0,
            _ => 1.0,
        };
        *transform = layout.place(at, sprite::size(&sprite.rows), z);
    }
}

impl Scene<'_> {
    fn factor(&self) -> usize {
        self.layout.sprites().factor()
    }

    /// A place in the smallest view's pixels, in the world view's.
    fn at(&self, (x, y): (f32, f32)) -> (f32, f32) {
        in_view(&self.layout, (x, y))
    }

    fn draw(&self, picture: Picture) -> Option<Drawn> {
        let is_title = matches!(self.menu, Menu::Title(_));
        match picture {
            Picture::Backdrop => Some(self.backdrop()),
            Picture::Heading if is_title => Some(self.heading()),
            Picture::Heading => self.race_name(),
            Picture::Prop(index) if is_title => self.prop(index),
            Picture::Frame => self.frame(),
            Picture::Figure(index) => self.figure(index),
            Picture::Prop(_) => None,
        }
    }

    /// Deep space with its stars.
    fn backdrop(&self) -> Drawn {
        let mut canvas = Canvas::new(&self.layout, SPACE);
        for (x, y) in stars(self.layout.pixels()) {
            canvas.pixels[y][x] = STAR;
        }
        let menu = &self.art.menu;
        let palette = vec![(SPACE, menu.space.into()), (STAR, menu.stars.into())];
        (canvas.into_rows(), palette, (0.0, 0.0))
    }

    /// The name, each pixel coming on at its own moment.
    fn heading(&self) -> Drawn {
        let mut rows = letters::rows(NAME);
        let width = rows[0].len();
        for (y, row) in rows.iter_mut().enumerate() {
            let lit = |(x, pixel): (usize, char)| {
                let at = (x as u32).wrapping_mul(73_856_093) ^ (y as u32).wrapping_mul(19_349_663);
                if u64::from(at) % FILL < self.ticks {
                    pixel
                } else {
                    CLEAR
                }
            };
            *row = row.chars().enumerate().map(lit).collect();
        }
        let rows = letters::enlarged(&rows, LARGE * self.factor());
        let left = (VIEW_WIDTH as f32 - (width * LARGE) as f32) / 2.0;
        (
            rows,
            vec![(INK, self.art.menu.title.into())],
            self.at((left, 11.0)),
        )
    }

    /// The name of the race in the box, under its face and a word to a line.
    fn race_name(&self) -> Option<Drawn> {
        let Menu::Race(cat) = self.menu else {
            return None;
        };
        // One more than the frame is wide, for names of an odd width.
        let width = SIDE + 1;
        let mut rows = Vec::new();
        for word in cat.race.name().split(' ') {
            rows.extend(letters::centred(letters::rows(word), width));
            rows.push(CLEAR.to_string().repeat(width));
        }
        let top = 70.0 - (rows.len() / 2) as f32;
        let ink = (INK, self.art.suit(cat.suit).colour.into());
        let rows = letters::enlarged(&rows, self.factor());
        Some((rows, vec![ink], self.at((FACE.0, top))))
    }

    /// The parade's `index`th walker, walking right.
    fn walker(&self, index: usize) -> Option<Drawn> {
        let (walkers, _) = parade::at(self.ticks);
        let placed = *walkers.get(index)?;
        let step = (self.ticks / if placed.is_running { 2 } else { 4 }) as usize % 2;
        let cat = |cat| self.art.cat_palette(cat);
        // Everyone in a row looks different.
        let human = |upgrades| human_palette(self.art, index, None, upgrades);
        // Which way each is drawn: a cat upright faces left, the rest right.
        let (frame, palette, drawn_left) = match placed.who {
            Walker::Cat(who) => (CAT_WALK[step], cat(who), true),
            Walker::Seated(who) => (CAT_WALK[0], cat(who), true),
            Walker::Pouncing(who) => (CAT_POUNCE[step], cat(who), false),
            Walker::Upgraded => (HUMAN_WALK[step], human(1), false),
            Walker::Human => (HUMAN_WALK[step], human(0), false),
            Walker::Bearer => (HUMAN_CARRY[step], human(0), false),
        };
        let mut rows: Vec<String> = self.layout.sprites().rows(frame);
        let height = (rows.len() / self.factor()) as i32;
        if drawn_left != placed.faces_left {
            rows = sprite::mirrored(&rows);
        }
        Some((
            rows,
            palette,
            self.at((
                placed.left as f32,
                (parade::FEET - height - placed.lift) as f32,
            )),
        ))
    }

    /// The `index`th thing the parade carries, if there is one.
    fn prop(&self, index: usize) -> Option<Drawn> {
        let (_, props) = parade::at(self.ticks);
        let prop = props.get(index)?;
        let human = &self.art.human;
        let menu = &self.art.menu;
        let palette = vec![
            (parade::GRIP, human.joint.into()),
            (parade::WOOD, menu.wood.into()),
            (parade::CLOTH, self.art.suits[3].colour.into()),
            (parade::BUBBLE, menu.prompt.into()),
            (parade::DOT, menu.space.into()),
            (
                parade::LEAF,
                self.art.jobs[Good::Rations as usize].colour.into(),
            ),
            (parade::STEEL, human.steel.into()),
            (parade::SPARK, menu.spark.into()),
            (parade::RING, human.joint.into()),
        ];
        let rows = letters::enlarged(&prop.rows, self.factor());
        Some((rows, palette, self.at((prop.left as f32, prop.top as f32))))
    }

    /// Where the cat for a suit or a race stands on its choice, and its index.
    fn spot(index: usize, menu: Menu) -> Option<(f32, f32)> {
        match menu {
            Menu::Suit(_) if index < Suit::ALL.len() => Some((10.0 + 36.0 * index as f32, 29.0)),
            Menu::Race(_) => {
                let (column, row) = ((index % 3) as f32, (index / 3) as f32);
                Some((8.0 + 26.0 * column, 3.0 + 26.0 * row))
            }
            _ => None,
        }
    }

    /// The box round the cat that would be chosen, in its suit.
    fn frame(&self) -> Option<Drawn> {
        let index = match self.menu {
            Menu::Suit(suit) => suit as usize,
            Menu::Race(cat) => cat.race as usize,
            Menu::Intro | Menu::Title(_) | Menu::Lounge(..) | Menu::Playing => return None,
        };
        let (x, y) = Self::spot(index, self.menu)?;
        let factor = self.factor();
        let (width, height) = (24 * factor, 26 * factor);
        let mut canvas = vec![vec![INK; width]; height];
        for row in &mut canvas[factor..height - factor] {
            row[factor..width - factor].fill(CLEAR);
        }
        let rows = canvas.into_iter().map(String::from_iter).collect();
        let ink = (INK, self.art.suit(self.menu.suit()?).colour.into());
        Some((rows, vec![ink], self.at((x - 4.0, y - 2.0))))
    }

    /// On the title one of the parade, on a choice a cat for a suit or a race,
    /// grey but for the one in the box.
    fn figure(&self, index: usize) -> Option<Drawn> {
        if matches!(self.menu, Menu::Title(_)) {
            return self.walker(index);
        }
        let race = Race::ALL[index];
        let size = self.layout.sprites();
        let at = Self::spot(index, self.menu)?;
        let rows = letters::enlarged(&size.rows(CAT_WALK[0]), 2);
        let palette = match self.menu {
            Menu::Suit(_) => self.art.cat_palette(Cat {
                suit: Suit::ALL[index],
                ..Cat::default()
            }),
            Menu::Race(cat) if cat.race == race => self.art.cat_palette(cat),
            _ => art::grey(self.art.cat_palette(Cat {
                race,
                ..Cat::default()
            })),
        };
        Some((rows, palette, self.at(at)))
    }
}

/// Where the stars are in a sky so many pixels wide and tall, always the same.
pub(in crate::game) fn stars(
    (width, height): (usize, usize),
) -> impl Iterator<Item = (usize, usize)> {
    let mut seed = 7_u32;
    (0..width * height / 200).map(move |_| {
        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        let at = (seed >> 8) as usize;
        (at % width, at / width % height)
    })
}

/// A place in the smallest view's pixels, in the world view's.
pub(in crate::game) fn in_view(layout: &Layout, (x, y): (f32, f32)) -> (f32, f32) {
    let (corner, factor) = (corner(layout), layout.sprites().factor() as f32);
    ((corner.0 + x * factor).floor(), corner.1 + y * factor)
}

/// The face of the race in the box, in a frame like the settings'.
pub(in crate::game) fn hung(menu: Menu, art: &Art, layout: &Layout) -> Option<Hung> {
    let Menu::Race(cat) = menu else {
        return None;
    };
    Some(Hung {
        face: Face::of(Who::Cat(cat)),
        at: in_view(layout, FACE),
        z: 1.0,
        frame: Some((art.menu.dim.into(), art.menu.panel.into())),
        is_crowned: false,
    })
}

/// How far down the smallest view the parade's room ends, in pixels, with a
/// gap under its feet that keeps the menu off it.
const PARADE_END: i32 = parade::FEET + 10;

/// The first row of cells under the parade, wherever the window puts it.
pub(in crate::game) fn under_parade(layout: &Layout) -> u16 {
    let factor = layout.sprites().factor();
    let bottom = PARADE_END as usize * factor + corner(layout).1 as usize;
    let rows = u16::try_from(bottom.div_ceil(2)).unwrap_or(u16::MAX);
    layout.world.y.saturating_add(rows)
}

pub(in crate::game) fn install(app: &mut App) {
    app.add_systems(Startup, spawn);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::layout::{self, screen_layout};

    #[test]
    fn the_name_fills_in() {
        let art = Art::standard();
        let scene = |ticks| Scene {
            menu: Menu::default(),
            ticks,
            layout: screen_layout(144, 42).unwrap(),
            art: &art,
        };
        let lit = |ticks| {
            let (rows, ..) = scene(ticks).heading();
            assert!(rows.iter().all(|row| row.len() == rows[0].len()));
            rows.concat().chars().filter(|pixel| *pixel == INK).count()
        };
        assert_eq!(lit(0), 0);
        assert!(lit(FILL / 2) > 0 && lit(FILL / 2) < lit(FILL));
        assert_eq!(lit(FILL), lit(FILL * 2));
    }

    #[test]
    fn the_parade_stays_between_the_name_and_the_menu() {
        let art = Art::standard();
        let scene = |ticks| Scene {
            menu: Menu::default(),
            ticks,
            layout: screen_layout(144, 42).unwrap(),
            art: &art,
        };
        let (rows, _, (_, top)) = scene(FILL).heading();
        let below = top + rows.len() as f32;
        let layout = scene(FILL).layout;
        let menu = 2.0 * f32::from(under_parade(&layout) - layout.world.y);
        for ticks in (0..2_000).step_by(3) {
            let scene = scene(ticks);
            let walkers = (0..Race::ALL.len()).filter_map(|index| scene.walker(index));
            let props = (0..2).filter_map(|index| scene.prop(index));
            for (rows, _, (_, y)) in walkers.chain(props) {
                let bottom = y + rows.len() as f32;
                assert!(y >= below && bottom <= menu, "at {ticks}: {y}..{bottom}");
            }
        }
    }

    #[test]
    fn the_parade_stands_on_one_line_and_has_no_one_more() {
        let art = Art::standard();
        for size in [layout::MINIMUM, layout::LARGE] {
            let layout = screen_layout(size.0, size.1).unwrap();
            let scene = Scene {
                menu: Menu::default(),
                ticks: 30,
                layout,
                art: &art,
            };
            let feet = |index| {
                let (rows, _, (_, top)) = scene.walker(index).unwrap();
                top + rows.len() as f32
            };
            assert_eq!(feet(0), feet(1), "{size:?}");
            let factor = layout.sprites().factor() as f32;
            assert_eq!(feet(0), corner(&layout).1 + parade::FEET as f32 * factor);
            assert!(scene.walker(2).is_none());
        }
    }
}
