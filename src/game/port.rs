//! The colony base from the inside: a corridor with rooms above and below it,
//! their names on the walls and their prices on the floors. In a smaller
//! window both are text on the walls.

use bevy_app::{App, Startup};
use bevy_ecs::prelude::{
    Commands, Component, DetectChanges, DetectChangesMut, Entity, Query, Res, Single, With,
};
use bevy_ecs::schedule::IntoScheduleConfigs;
use bevy_transform::components::Transform;
use plurimus::ratatui_core::layout::Rect;
use plurimus::ratatui_core::style::{Color, Style};
use plurimus::ratatui_core::text::Line;
use plurimus::sprite::PixelBlock;
use plurimus::widget::{UiArea, UiWidget};

use super::art::{self, Art, INFORMANT, JOB_ICONS, MILK_BAR, STALLED, SURVEY, VET};
use super::canvas::Canvas;
use super::hud::{self, NOWHERE, TextCamera, Written};
use super::layout::{Layout, PORT, Screen};
use super::letters;
use super::look::Look;
use super::play::{Play, SEAT};
use super::scenes;
use super::sprite::SpriteSize;
use super::title::NAME;
use crate::sim::{
    Area, CORRIDOR, Doors, Room, Rules, STALLS, SUBPIXELS, VIEW_HEIGHT, VIEW_WIDTH, WorldId,
};

pub(in crate::game) const WALL: char = 'W';
const EDGE: char = 'E';
pub(in crate::game) const FLOOR: char = 'F';
const SEAM: char = 'S';
const WAY_OUT: char = 'X';
const STRIPE: char = 'y';
const DARK: char = 'd';
/// The boards across the opening of a room that is shut.
const BOARD: char = 'u';
const STALL: char = 'B';
const STRAW: char = 'Z';
pub(in crate::game) const WRITING: char = 'T';
/// The ground of the world outside.
const OUTSIDE: char = 'G';
/// The hair and the skin of the humans in the stalls, by how they look.
const LOOK_INKS: [(char, char); 6] = [
    ('A', 'N'),
    ('C', 'P'),
    ('H', 'Q'),
    ('J', 'R'),
    ('K', 'U'),
    ('L', 'Y'),
];
/// Each job's floor and colour, in the order of the jobs.
const JOB_FLOORS: [char; 4] = ['1', '2', '3', '4'];
const JOB_INKS: [char; 4] = ['5', '6', '7', '8'];

// Where things stand, in the rules' pixels: 144 across and 80 down.

/// How wide the ground beside the base is, and the way out to it.
const YARD: i32 = 3;
const DOORSTEP: i32 = 4;
/// How far apart the corridor's seams are.
const SEAMS: i32 = 12;
/// How much further than its floor a room's opening reaches on each side.
const OPENING: i32 = 1;
/// The side of the Depot's stalls, without the rail at the foot of each.
const STALL_SIDE: i32 = STALLS - 1;

/// What the base has to sell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::game) struct Stock {
    /// Humans in the Depot, and what one costs.
    pub humans: i32,
    pub human_price: i32,
    /// What an outfit costs whoever is in there, or you when nobody has a turn.
    pub outfit_price: i32,
    /// The Alloy The Vet takes for the next visit of the human in there, or of one new to
    /// it. `None` after the last.
    pub visit: Option<i32>,
}

impl Stock {
    fn now(play: &Play) -> Self {
        let (colony, rules) = (&play.view().colony, play.rules());
        let turn = play.view().phase.turn();
        Self {
            humans: colony.depot,
            human_price: colony.human_price,
            outfit_price: turn.map_or_else(
                || colony.outfit_price(SEAT, false, rules),
                |turn| turn.outfit_price(colony, rules),
            ),
            visit: rules
                .turn
                .next_visit(turn.map_or(0, |turn| turn.hands.upgrades())),
        }
    }
}

/// The base's inside, one sprite the size of the world view, and the stock it
/// shows while someone is in there to see it.
#[derive(Component, Debug)]
pub(in crate::game) struct Base(Option<Stock>);

/// What is written on the wall at a room.
#[derive(Component, Debug)]
pub(in crate::game) struct Label(Room);

fn spawn(mut commands: Commands, camera: Single<Entity, With<TextCamera>>) {
    let sprite = (PixelBlock::default(), Transform::default());
    commands.spawn((Base(None), sprite, PORT));
    for room in Room::ALL {
        commands.spawn((Label(room), hud::unwritten(*camera)));
    }
}

/// A room's name and price as one line.
fn sign(room: Room, play: &Play) -> String {
    let (name, price) = writing(room, play.rules(), Stock::now(play));
    format!("{name} {price}").trim_end().to_owned()
}

/// The colours of all the base is drawn in, on this world.
pub(in crate::game) fn palette(art: &Art, world: WorldId) -> Vec<(char, Color)> {
    let jobs = JOB_INKS.into_iter().zip(&art.jobs);
    let looks = LOOK_INKS.into_iter().zip(&art.human.looks);
    art::palette(&art.base)
        .into_iter()
        .chain([(OUTSIDE, art.field(world).ground.into())])
        .chain(jobs.map(|(ink, job)| (ink, job.colour.into())))
        .chain([('c', art.human.overalls.into()), ('k', art.boots.into())])
        .chain(
            looks.flat_map(|((hair, skin), look)| {
                [(hair, look.hair.into()), (skin, look.skin.into())]
            }),
        )
        .collect()
}

pub(in crate::game) const fn area(left: i32, top: i32, width: i32, height: i32) -> Area {
    Area {
        left,
        top,
        width,
        height,
    }
}

/// The base as rows of letters, one a pixel, with these ways out and this `stock`.
pub(in crate::game) fn rows(
    layout: &Layout,
    rules: &Rules,
    doors: Doors,
    stock: Stock,
) -> Vec<String> {
    let mut canvas = Canvas::new(layout, WALL);
    canvas.shell(doors);
    for room in Room::ALL {
        if rules.is_open(room) {
            canvas.room(room);
        } else {
            canvas.boards(room);
        }
        if canvas.size == SpriteSize::Full {
            let (name, price) = writing(room, rules, stock);
            let (name_top, price_top) = writing_tops(room);
            let middle = canvas.measure(middle(room));
            canvas.write(&name, (middle, canvas.measure(name_top) + 1));
            canvas.write(&price, (middle, canvas.measure(price_top)));
        }
    }
    canvas.stalls(stock.humans);
    canvas.into_rows()
}

/// How far from the left a room's middle is.
const fn middle(room: Room) -> i32 {
    room.area().middle().x / SUBPIXELS
}

/// How far down a room's name on the wall and the price on its floor are.
const fn writing_tops(room: Room) -> (i32, i32) {
    if room.is_above() {
        (1, 19)
    } else {
        (room.area().bottom(), 57)
    }
}

/// A room's name, and what it charges, or that it is shut.
fn writing(room: Room, rules: &Rules, stock: Stock) -> (String, String) {
    if !rules.is_open(room) {
        return ("CLOSED".into(), String::new());
    }
    let rules = &rules.turn;
    let (name, price) = match room {
        Room::Outfitter(job) => {
            let price = match stock.outfit_price {
                0 => "FREE".into(),
                price => price.to_string(),
            };
            return (job.name().to_uppercase(), price);
        }
        Room::Vet => {
            let price = stock.visit.map(|alloy| format!("{alloy} ALLOY"));
            ("THE VET", price.unwrap_or_else(|| "DONE".into()))
        }
        Room::Depot => (NAME, stock.human_price.to_string()),
        Room::Survey => ("SURVEY", rules.survey_price.to_string()),
        Room::Informant => ("HEARSAY", rules.tip_price.to_string()),
        Room::MilkBar => ("MILK BAR", String::new()),
    };
    (name.into(), price)
}

/// Painting the parts of the base.
impl Canvas {
    /// A distance in the rules' pixels, in the picture's.
    fn measure(&self, pixels: i32) -> usize {
        self.spread(pixels as usize)
    }

    /// Paints part of the base, given in the rules' pixels.
    fn block(&mut self, area: Area, ink: char) {
        let [left, top, right, bottom] =
            [area.left, area.top, area.right(), area.bottom()].map(|edge| self.measure(edge));
        self.fill((left, top), (right - left, bottom - top), ink);
    }

    /// The walls all round, the corridor, and at each of its ends the way out or
    /// another wall.
    fn shell(&mut self, doors: Doors) {
        let (width, unit) = (self.pixels[0].len(), self.unit);
        let foot = self.measure(VIEW_HEIGHT) - unit;
        self.fill((0, 0), (width, unit), EDGE);
        self.fill((0, foot), (width, unit), EDGE);
        self.block(CORRIDOR, FLOOR);
        let (top, height) = (self.measure(CORRIDOR.top), self.measure(CORRIDOR.height));
        for seam in (SEAMS..VIEW_WIDTH).step_by(SEAMS as usize) {
            self.fill((self.measure(seam), top), (1, height), SEAM);
        }
        for (is_open, is_left) in [(doors.west, true), (doors.east, false)] {
            if is_open {
                self.way_out(is_left);
            } else {
                self.shut_end(is_left);
            }
        }
    }

    /// The ground beside the base at one end, and the way out to it.
    fn way_out(&mut self, is_left: bool) {
        let (yard, left, stripe) = if is_left {
            (0, 0, 0)
        } else {
            (VIEW_WIDTH - YARD, VIEW_WIDTH - DOORSTEP, VIEW_WIDTH - 1)
        };
        self.block(area(yard, 0, YARD, VIEW_HEIGHT), OUTSIDE);
        self.block(area(left, CORRIDOR.top, DOORSTEP, CORRIDOR.height), WAY_OUT);
        for down in (0..CORRIDOR.height).step_by(4) {
            self.block(area(stripe, CORRIDOR.top + down, 1, 2), STRIPE);
        }
        for top in [CORRIDOR.top - 2, CORRIDOR.bottom()] {
            self.block(area(left, top, DOORSTEP, 2), EDGE);
        }
    }

    /// The wall across an end that would lead off the map.
    fn shut_end(&mut self, is_left: bool) {
        let (left, face) = if is_left {
            (0, Doors::WALL - 1)
        } else {
            (VIEW_WIDTH - Doors::WALL, VIEW_WIDTH - Doors::WALL)
        };
        let across = |left, width| area(left, CORRIDOR.top, width, CORRIDOR.height);
        self.block(across(left, Doors::WALL), WALL);
        self.block(across(face, 1), EDGE);
    }

    /// A room's floor, its opening, and what stands along its back wall.
    fn room(&mut self, room: Room) {
        let inside = room.area();
        self.block(inside, floor_ink(room));
        self.opening(room);
        let Some((sprite, ink)) = furniture(room) else {
            return;
        };
        let rows = self.size.rows(sprite);
        let left = self.measure(middle(room)) - rows[0].len() / 2;
        let top = if room.is_above() {
            self.measure(inside.top) + self.unit
        } else {
            self.measure(inside.bottom()) - rows.len()
        };
        // Only an outfitter's picture is all one colour.
        if let Some(ink) = ink {
            self.crates((left, top), rows.len(), ink);
        }
        self.paint((left, top), &rows, ink);
    }

    /// A room that is shut: nothing but dark, behind two boards across its opening that
    /// nobody nailed on straight.
    fn boards(&mut self, room: Room) {
        let gap = gap(room);
        self.block(room.area(), DARK);
        self.block(gap, DARK);
        for (inside, aside) in [(0, 0), (4, 3)] {
            let top = if room.is_above() {
                gap.bottom() - 2 - inside
            } else {
                gap.top + inside
            };
            self.block(area(gap.left - 3 + aside, top, gap.width + 3, 2), BOARD);
        }
    }

    /// The gap in the wall between a room and the corridor.
    fn opening(&mut self, room: Room) {
        self.block(gap(room), floor_ink(room));
    }

    /// An outfitter's dark board behind its picture, and its goods either side.
    fn crates(&mut self, (left, top): (usize, usize), side: usize, ink: char) {
        let unit = self.unit;
        self.fill((left - unit, top), (side + 2 * unit, side + 2 * unit), DARK);
        for across in [left - 5 * unit, left + side + 2 * unit] {
            for down in [0, 4 * unit] {
                let crate_at = (across, top + unit + down);
                self.fill(crate_at, (3 * unit, 3 * unit), ink);
            }
        }
    }

    /// The Depot's stalls along three of its walls, with a human in as many as
    /// there are and straw in the rest.
    fn stalls(&mut self, stock: i32) {
        let depot = Room::Depot.area();
        let back = depot.top + 3 * STALLS;
        self.block(area(depot.left, back - 1, depot.width, STALLS + 1), EDGE);
        for left in [depot.left, depot.right() - STALLS] {
            self.block(area(left, depot.top, STALLS, 3 * STALLS), EDGE);
        }
        let sides = [depot.left, depot.right() - STALL_SIDE].into_iter();
        let sides = sides.flat_map(|left| (0..3).map(move |row| (left, depot.top + row * STALLS)));
        let behind = (0..6).map(|column| (depot.left + column * (STALLS + 1), back));
        for ((left, top), place) in sides.chain(behind).zip(0..) {
            let stall = area(left, top, STALL_SIDE, STALL_SIDE);
            self.block(stall, STALL);
            let foot = self.measure(stall.bottom());
            if place < stock {
                let (hair, skin) = LOOK_INKS[place as usize % LOOK_INKS.len()];
                let human = self.size.rows(STALLED);
                let human: Vec<_> = human
                    .iter()
                    .map(|row| {
                        row.replace('h', &hair.to_string())
                            .replace('s', &skin.to_string())
                    })
                    .collect();
                let spare = self.measure(STALL_SIDE) - human[0].len();
                let at = (self.measure(left) + spare / 2, foot - human.len());
                self.paint(at, &human, None);
            } else {
                let (from, to) = (self.measure(left), self.measure(stall.right()));
                self.fill((from, foot - self.unit), (to - from, self.unit), STRAW);
            }
        }
    }

    /// Writes in our own letters, with the middle of the first row at a place.
    fn write(&mut self, text: &str, (middle, top): (usize, usize)) {
        let rows = letters::rows(text);
        self.paint((middle - rows[0].len() / 2, top), &rows, Some(WRITING));
    }
}

pub(in crate::game) const fn floor_ink(room: Room) -> char {
    match room {
        Room::Outfitter(job) => JOB_FLOORS[job as usize],
        Room::Vet => 'V',
        Room::Depot => 'D',
        Room::Survey => 'O',
        Room::Informant => 'I',
        Room::MilkBar => 'M',
    }
}

/// The gap in the wall between a room and the corridor.
const fn gap(room: Room) -> Area {
    let (floor, inside) = (room.floor(), room.area());
    let (top, height) = if room.is_above() {
        (inside.bottom(), CORRIDOR.top - inside.bottom())
    } else {
        (CORRIDOR.bottom(), inside.top - CORRIDOR.bottom())
    };
    let (left, width) = (floor.left - OPENING, floor.width + 2 * OPENING);
    area(left, top, width, height)
}

/// What stands along a room's back wall, and its colour when it has only one.
const fn furniture(room: Room) -> Option<(&'static str, Option<char>)> {
    match room {
        Room::Outfitter(job) => {
            let job = job as usize;
            Some((JOB_ICONS[job], Some(JOB_INKS[job])))
        }
        Room::Vet => Some((VET, None)),
        Room::Survey => Some((SURVEY, None)),
        Room::MilkBar => Some((MILK_BAR, None)),
        Room::Informant => Some((INFORMANT, None)),
        Room::Depot => None,
    }
}

/// Draws the base while something goes on in it, and again when its size or the
/// stock or its prices change. Plurimus goes over every pixel of a sprite in each
/// frame, also on a layer that doesn't show, so outside it has none.
pub(in crate::game) fn draw(
    play: Res<Play>,
    (screen, art): (Res<Screen>, Res<Art>),
    mut bases: Query<(&mut Base, &mut PixelBlock, &mut Transform)>,
) {
    let Some(layout) = screen.0 else {
        return;
    };
    let stock = is_open(&play).then(|| Stock::now(&play));
    for (mut base, mut sprite, mut transform) in &mut bases {
        if screen.is_changed() || base.0 != stock {
            base.0 = stock;
            sprite.palette = palette(&art, play.view().colony.world);
            let doors = Doors::of(play.view().colony.port);
            sprite.rows =
                stock.map_or_else(Vec::new, |stock| rows(&layout, play.rules(), doors, stock));
            *transform = layout.place((0.0, 0.0), layout.pixels(), 0.0);
        }
    }
}

/// Whether the trader whose turn it is walks in the base.
fn is_inside(play: &Play) -> bool {
    play.walker().is_some_and(|walker| walker.is_in_port)
}

/// Whether something goes on in the base: a turn, or a day off.
fn is_open(play: &Play) -> bool {
    is_inside(play) || scenes::is_inside(play)
}

/// Whether the inside of the base is what the screen shows.
pub(in crate::game) fn is_shown(play: &Play, look: &Look) -> bool {
    is_open(play) && look.plot().is_none()
}

/// Puts the text on the walls while someone is in the base, in a window too
/// small for our own letters.
pub(in crate::game) fn label(
    play: Res<Play>,
    (screen, look, art): (Res<Screen>, Res<Look>, Res<Art>),
    mut labels: Query<(&Label, &mut Written, &mut UiWidget, &mut UiArea)>,
) {
    let is_shown = is_shown(&play, &look);
    let is_text = |layout: &Layout| is_shown && layout.sprites() == SpriteSize::Half;
    let layout = screen.0.filter(is_text);
    let style = Style::new().fg(art.ink(WRITING)).bg(art.ink(WALL));
    for (&Label(room), mut written, mut widget, mut area) in &mut labels {
        if layout.is_some() {
            let text = vec![Line::from(sign(room, &play))];
            written.write(text, &mut widget, |text| text.centered().style(style));
        }
        let place = layout.map_or(NOWHERE, |layout| {
            let inside = room.area();
            let pixels = |rules: i32| layout.scaled(rules as f32) as u16;
            Rect::new(
                layout.world.x + pixels(inside.left),
                layout.world.y + pixels(writing_tops(room).0).div_ceil(2),
                pixels(inside.width),
                1,
            )
        });
        area.set_if_neq(UiArea::Fixed(place));
    }
}

pub(in crate::game) fn install(app: &mut App) {
    app.add_systems(Startup, spawn.after(hud::spawn));
}
