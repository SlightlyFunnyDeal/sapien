//! The summary between rounds and at the end: what each trader has and what it
//! comes to, the highest standing on top. In a large window all of it is in our
//! own letters. In a smaller one only the title and the colony's total are, and
//! the rest is text. At the end the humans get a row too, after a moment.

mod table;

use bevy_app::{App, Startup};
use bevy_ecs::prelude::{
    Commands, Component, DetectChangesMut, Entity, Local, Query, Res, Single, With, Without,
};
use bevy_ecs::schedule::IntoScheduleConfigs;
use bevy_transform::components::Transform;
use plurimus::ratatui_core::layout::Rect;
use plurimus::ratatui_core::style::{Color, Style};
use plurimus::ratatui_core::text::Line;
use plurimus::sprite::PixelBlock;
use plurimus::widget::{UiArea, UiWidget};
use table::{Row, adds_up, colony, first, table, who};
pub(in crate::game) use table::{message, ranking, verdict};

use super::art::{self, Art, CAT_WALK, CROWN, HUMAN_WALK, PAW};
use super::canvas::Canvas;
use super::hud::{self, NOWHERE, TextCamera, Written};
use super::layout::{Layout, SUMMARY, Screen};
use super::letters::{self, INK};
use super::play::Play;
use super::portrait::{Face, Hung, Who};
use super::sprite::{self, CLEAR, SpriteSize};
use crate::host::Name;
use crate::sim::{Cat, Crowd, Phase, SEATS, VIEW_HEIGHT, VIEW_WIDTH, View, WorldId};

/// The most rows there are: the traders' and the humans'.
const ROWS: usize = SEATS + 1;

/// The sprites of the screen, from back to front. Those of a row are numbered
/// from the top.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::game) enum Picture {
    Floor,
    Title,
    Colony,
    /// Whoever the row is about.
    Figure(usize),
    /// The row's lines, in a large window.
    Lines(usize),
    /// On whoever has won.
    Crown,
    /// Beside a trader who has gone on, while others still read.
    Paw(usize),
}

/// A row's lines, as text in a small window.
#[derive(Component, Debug)]
pub(in crate::game) struct Caption(usize);

/// Where things go, in pixels from the top left of the smallest view or, with
/// large letters, of one twice that size.
struct Places {
    title: f32,
    /// The first row's top, and how far down the next one is.
    rows: (f32, f32),
    /// How far down the next row is after a trader's and after the humans', once
    /// they have one.
    tight: (f32, f32),
    /// How far a human below someone else stands above the top of their lines,
    /// being taller than a cat.
    lift: f32,
    cats: f32,
    /// The top left of a paw print, below the top of its row.
    paws: (f32, f32),
    /// Where the lines start and end.
    lines: (f32, f32),
    colony: f32,
    /// The top left of the face of whoever leads.
    face: (f32, f32),
}

const SMALL: Places = Places {
    title: 1.0,
    rows: (10.0, 15.0),
    tight: (12.0, 12.0),
    lift: 1.0,
    cats: 6.0,
    paws: (15.0, 4.0),
    lines: (21.0, 79.0),
    colony: 73.0,
    face: (88.0, 14.0),
};

const LARGE: Places = Places {
    title: 2.0,
    rows: (16.0, 33.0),
    tight: (31.0, 19.0),
    lift: 8.0,
    cats: 8.0,
    paws: (28.0, 8.0),
    lines: (40.0, 176.0),
    colony: 150.0,
    face: (180.0, 30.0),
};

fn spawn(mut commands: Commands, camera: Single<Entity, With<TextCamera>>) {
    let mut pictures = vec![
        Picture::Floor,
        Picture::Title,
        Picture::Colony,
        Picture::Crown,
    ];
    for row in 0..ROWS {
        pictures.extend([Picture::Figure(row), Picture::Lines(row), Picture::Paw(row)]);
        commands.spawn((Caption(row), hud::unwritten(*camera)));
    }
    for picture in pictures {
        commands.spawn((
            picture,
            PixelBlock::default(),
            Transform::default(),
            SUMMARY,
        ));
    }
}

/// What the screen was last drawn for: nothing on it changes until one of
/// these does.
type Drawn = Option<(Title, Layout, Traders, Option<Crowd>)>;

/// What there is to show of the traders beside their standings: their cats, what they go
/// by, and who has gone on.
type Traders = ([Cat; SEATS], [Name; SEATS], [bool; SEATS]);

/// What the screen is the summary of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::game) enum Title {
    BeforeTheFirst,
    After(u32),
    /// The last round on a world that isn't the last one.
    AfterWorld(WorldId),
    /// The worlds that are done, before the first round on the next.
    Campaign,
    Final,
}

/// What the screen shows.
struct Summary<'a> {
    title: Title,
    /// Whether it adds up what everybody came to on more worlds than one.
    has_worlds: bool,
    /// Who has what, the highest standing first.
    table: Vec<Row>,
    layout: Layout,
    art: &'a Art,
    cats: [Cat; SEATS],
    /// Who has gone on, by seat.
    ready: [bool; SEATS],
}

/// Draws the summary between rounds, before the first and after the last.
pub(in crate::game) fn draw(
    play: Res<Play>,
    (art, screen): (Res<Art>, Res<Screen>),
    mut drawn: Local<Drawn>,
    mut pictures: Query<(&Picture, &mut PixelBlock, &mut Transform)>,
    mut captions: Query<(&Caption, &mut Written, &mut UiWidget, &mut UiArea), Without<Picture>>,
) {
    let view = play.view();
    let traders = (view.colony.cats, play.names(), view.ready);
    let now = title(view)
        .zip(screen.0)
        .map(|(title, layout)| (title, layout, traders, play.humans()));
    if *drawn == now {
        return;
    }
    *drawn = now;
    let Some((title, layout, (cats, _, ready), _)) = now else {
        // Plurimus reads every sprite's rows each frame, shown or not.
        for (_, mut sprite, _) in &mut pictures {
            sprite.rows.clear();
        }
        for (.., mut area) in &mut captions {
            area.set_if_neq(UiArea::Fixed(NOWHERE));
        }
        return;
    };
    let summary = Summary {
        title,
        has_worlds: adds_up(view),
        table: table(&play),
        layout,
        art: &art,
        cats,
        ready,
    };
    for (picture, mut sprite, mut transform) in &mut pictures {
        let (rows, palette, at) = summary.draw(*picture);
        let size = sprite::size(&rows);
        let z = match picture {
            Picture::Floor => 0.0,
            Picture::Crown => 2.0,
            // Whoever stands lower is in front.
            Picture::Figure(row) => 0.1f32.mul_add(*row as f32, 1.0),
            _ => 1.0,
        };
        *transform = layout.place(at, size, z);
        (sprite.rows, sprite.palette) = (rows, palette);
    }
    for (Caption(row), mut written, mut widget, mut area) in &mut captions {
        let (text, at, colour) = summary.caption(*row);
        *area = UiArea::Fixed(at);
        let style = Style::new().fg(colour).bg(art.summary.floor.into());
        written.write(text, &mut widget, |text| text.style(style));
    }
}

/// What the summary on screen is of, if one is.
fn title(view: &View) -> Option<Title> {
    let journey = &view.journey;
    match (&view.phase, view.colony.round) {
        (Phase::Standings { .. }, 0) if journey.done.is_empty() => Some(Title::BeforeTheFirst),
        (Phase::Standings { .. }, 0) => Some(Title::Campaign),
        (Phase::Standings { .. }, _) if journey.next.is_some() => {
            Some(Title::AfterWorld(view.colony.world))
        }
        (Phase::Standings { .. }, round) => Some(Title::After(round)),
        (Phase::Over, _) => Some(Title::Final),
        _ => None,
    }
}

/// The face of whoever is first on the summary on screen, in a frame of their
/// colour, and with a crown once that is final. Before the first round nobody has
/// earned it.
pub(in crate::game) fn hung(play: &Play, art: &Art, layout: &Layout) -> Option<Hung> {
    let title = title(play.view()).filter(|title| *title != Title::BeforeTheFirst)?;
    let who = first(play);
    let (corner, (x, y)) = (corner(layout), places(layout).face);
    Some(Hung {
        face: Face::of(who),
        at: (corner.0 + x, corner.1 + y),
        z: 1.0,
        frame: Some((who.colour(art), art.summary.floor.into())),
        is_crowned: title == Title::Final,
    })
}

fn places(layout: &Layout) -> &'static Places {
    match layout.sprites() {
        SpriteSize::Full => &LARGE,
        SpriteSize::Half => &SMALL,
    }
}

/// Where the top left of the screen's own area is, in the middle of the world
/// view. It is on a whole cell, as text has to be.
pub(in crate::game) fn corner(layout: &Layout) -> (f32, f32) {
    let factor = layout.sprites().factor();
    let (width, height) = layout.pixels();
    let across = (width - VIEW_WIDTH as usize * factor) / 2;
    let down = (height - VIEW_HEIGHT as usize * factor) / 4 * 2;
    (across as f32, down as f32)
}

/// The top of the lines of the trader at `rank` while only traders have rows,
/// from the area's own.
fn top(layout: &Layout, rank: usize) -> f32 {
    let (first, apart) = places(layout).rows;
    first + apart * rank as f32
}

/// Where the top left of the cat of the trader at `rank` goes in the world
/// view, and how far down it is from the area's own top.
pub(in crate::game) fn cat_place(layout: &Layout, rank: usize) -> ((f32, f32), f32) {
    let corner = corner(layout);
    let at = (corner.0 + places(layout).cats, corner.1 + top(layout, rank));
    (at, corner.1)
}

/// Where rows start to be in the middle of a view `factor` times the smallest.
fn centred(rows: &[String], factor: usize) -> f32 {
    ((VIEW_WIDTH as usize * factor - rows[0].len()) / 2) as f32
}

impl Summary<'_> {
    /// Whether the humans have their row.
    fn has_humans(&self) -> bool {
        self.table.len() == ROWS
    }

    /// The top of the lines of the row at `rank`, from the area's own.
    fn top(&self, rank: usize) -> f32 {
        if !self.has_humans() {
            return top(&self.layout, rank);
        }
        let places = places(&self.layout);
        let (trader, humans) = places.tight;
        let above = self.table[..rank].iter().map(|row| match row {
            Row { seat: Some(_), .. } => trader,
            Row { seat: None, .. } => humans,
        });
        places.rows.0 + above.sum::<f32>()
    }

    /// The colour of a row's lines.
    fn colour(&self, row: &Row) -> Color {
        who(row.seat, self.cats).colour(self.art)
    }

    /// Whoever the row at `rank` is about, their colours, and how far below the
    /// area's top they stand.
    fn figure(&self, rank: usize) -> (Vec<String>, Vec<(char, Color)>, f32) {
        let size = self.layout.sprites();
        let top = self.top(rank);
        let who = who(self.table[rank].seat, self.cats);
        let palette = who.palette(self.art);
        match who {
            Who::Cat(_) => (size.rows(CAT_WALK[0]), palette, top),
            Who::Human => {
                let lift = if rank == 0 {
                    0.0
                } else {
                    places(&self.layout).lift
                };
                (size.rows(HUMAN_WALK[0]), palette, top - lift)
            }
        }
    }

    /// Whether the row at `rank` is of a trader who has gone on.
    fn has_gone_on(&self, rank: usize) -> bool {
        let seat = self.table.get(rank).and_then(|row| row.seat);
        seat.is_some_and(|seat| self.ready[usize::from(seat.0)])
    }

    /// The paw print in the row at `rank`, its colour, and where it goes in the area.
    fn paw(&self, rank: usize) -> (Vec<String>, Vec<(char, Color)>, (f32, f32)) {
        let rows = self.layout.sprites().rows(PAW);
        let (left, down) = places(&self.layout).paws;
        let palette = vec![('a', self.colour(&self.table[rank]))];
        (rows, palette, (left, self.top(rank) + down))
    }

    fn is_large(&self) -> bool {
        self.layout.sprites() == SpriteSize::Full
    }

    /// A picture's rows and colours, and where its top left corner goes.
    fn draw(&self, picture: Picture) -> (Vec<String>, Vec<(char, Color)>, (f32, f32)) {
        let places = places(&self.layout);
        let factor = self.layout.sprites().factor();
        let (left, right) = places.lines;
        let title = vec![(INK, self.art.summary.title.into())];
        let (rows, palette, (x, y)) = match picture {
            Picture::Floor => {
                let rows = Canvas::new(&self.layout, INK).into_rows();
                return (rows, vec![(INK, self.art.summary.floor.into())], (0.0, 0.0));
            }
            Picture::Title => {
                let rows = letters::enlarged(&letters::rows(&self.title.text()), factor);
                let left = centred(&rows, factor);
                (rows, title, (left, places.title))
            }
            Picture::Colony if !self.has_humans() => {
                let (rows, left) = self.total((left, right));
                (rows, title, (left, places.colony))
            }
            Picture::Figure(rank) if rank < self.table.len() => {
                let (rows, palette, top) = self.figure(rank);
                (rows, palette, (places.cats, top))
            }
            Picture::Crown if self.title == Title::Final => {
                let rows = self.layout.sprites().rows(CROWN);
                // Its lower half is over the ears.
                let up = (rows.len() / 2) as f32;
                let at = (places.cats, self.top(0) - up);
                (rows, art::palette(&self.art.summary.crown), at)
            }
            Picture::Paw(rank) if self.has_gone_on(rank) => self.paw(rank),
            Picture::Lines(rank) if self.is_large() && rank < self.table.len() => {
                let row = &self.table[rank];
                let rows = lettered(&row.lines, (right - left) as usize);
                (rows, vec![(INK, self.colour(row))], (left, self.top(rank)))
            }
            _ => (Vec::new(), Vec::new(), (0.0, 0.0)),
        };
        let corner = corner(&self.layout);
        (rows, palette, (corner.0 + x, corner.1 + y))
    }

    /// What everybody comes to together, between these columns, and where that begins.
    fn total(&self, (left, right): (f32, f32)) -> (Vec<String>, f32) {
        let total = colony(&self.table).to_string();
        let label = if self.has_worlds {
            "COLONIES"
        } else {
            "COLONY"
        };
        if self.is_large() {
            let width = (right - left) as usize;
            return (letters::spread(label, &total, width), left);
        }
        let rows = letters::rows(&format!("{label} {total}"));
        let left = centred(&rows, self.layout.sprites().factor());
        (rows, left)
    }

    /// A row's text, the cells it covers, and its colour. A large window has it
    /// in letters instead.
    fn caption(&self, rank: usize) -> (Vec<Line<'static>>, Rect, Color) {
        let Some(whose) = self.table.get(rank).filter(|_| !self.is_large()) else {
            return (Vec::new(), NOWHERE, Color::Reset);
        };
        let (left, right) = places(&self.layout).lines;
        let width = (right - left) as usize;
        let line = |(label, number): &(String, String)| {
            let wide = width - label.len();
            Line::from(format!("{label}{number:>wide$}"))
        };
        let text: Vec<_> = whose.lines.iter().map(line).collect();
        let (x, y) = (left, self.top(rank));
        let corner = corner(&self.layout);
        let (x, y) = ((corner.0 + x) as u16, (corner.1 + y) as u16);
        let (column, row) = (self.layout.world.x + x, self.layout.world.y + y / 2);
        let area = Rect::new(column, row, width as u16, text.len() as u16);
        (text, area, self.colour(whose))
    }
}

impl Title {
    fn text(self) -> String {
        match self {
            Self::BeforeTheFirst => "BEFORE ROUND 1".into(),
            Self::After(round) => format!("AFTER ROUND {round}"),
            Self::AfterWorld(world) => format!("AFTER {}", world.name().to_uppercase()),
            Self::Campaign => "CAMPAIGN".into(),
            Self::Final => "FINAL STANDINGS".into(),
        }
    }
}

/// A row's lines in our own letters, `width` pixels across.
fn lettered(lines: &[(String, String)], width: usize) -> Vec<String> {
    let blank = CLEAR.to_string().repeat(width);
    lines
        .iter()
        .flat_map(|(label, number)| {
            let mut rows = letters::spread(label, number, width);
            rows.push(blank.clone());
            rows
        })
        .collect()
}

pub(in crate::game) fn install(app: &mut App) {
    app.add_systems(Startup, spawn.after(hud::spawn));
}
