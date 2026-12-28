//! One box in the middle of the world view: the pause box, the report on an
//! uprising, what happened to this client's trader, and text that passes, which
//! is a change of the bots' speed or of the sound. A new text takes the place of
//! the one before.

pub(in crate::game) mod beside;

use std::time::Duration;

use bevy_app::{App, Startup};
use bevy_ecs::prelude::{
    Commands, Component, DetectChangesMut, Entity, Local, Res, ResMut, Resource, Single, With,
};
use bevy_ecs::schedule::IntoScheduleConfigs;
use bevy_time::Time;
use bevy_transform::components::Transform;
use plurimus::ratatui_core::layout::Rect;
use plurimus::ratatui_core::style::{Color, Style};
use plurimus::ratatui_core::text::Line;
use plurimus::sprite::PixelBlock;
use plurimus::widget::UiArea;

use super::art::Art;
use super::cue::Sound;
use super::hud::{self, Drawing, NOWHERE, OverCamera};
use super::layout::{Layout, OVERLAY, Screen};
use super::letters;
use super::menu::Menu;
use super::news;
use super::online::Online;
use super::pause::{self, Open};
use super::play::Play;
use super::portrait::{Face, Hung, Who};
use super::report;
use super::sprite::{self, CLEAR};

/// How long a text stays.
const SHOWN: Duration = Duration::from_secs(2);

/// In front of everything in the world view.
pub(in crate::game) const OVERLAY_Z: f32 = 50.0;

/// What the box's letters are drawn in: bright text, the edge with whatever is
/// less bright, and the inside.
const TEXT: char = 'b';
const EDGE: char = 'd';
const INSIDE: char = 'k';

/// What the overlay says, and for how much longer.
#[derive(Resource, Debug, Default)]
pub(in crate::game) struct Overlay {
    text: String,
    left: Duration,
}

impl Overlay {
    /// Shows `text` for a moment, in place of whatever was shown.
    pub fn show(&mut self, text: impl Into<String>) {
        (self.text, self.left) = (text.into(), SHOWN);
    }

    /// What it says, while it is shown.
    pub fn text(&self) -> Option<&str> {
        (!self.left.is_zero()).then_some(self.text.as_str())
    }
}

/// The overlay's box, and the face in it before a turn. It is terminal text in a
/// small window and in our letters in a large one, and with a face it is a picture
/// in both.
#[derive(Component, Debug)]
pub(in crate::game) struct Boxed(pub Option<Hung>);

fn spawn(mut commands: Commands, camera: Single<Entity, With<OverCamera>>) {
    let lettered = (PixelBlock::default(), Transform::default(), OVERLAY);
    commands.spawn((Boxed(None), hud::unwritten(*camera), lettered));
}

/// Says so when the bots' speed or the sound changes in play. Before a game the
/// settings show both.
pub(in crate::game) fn announce(
    (play, sound, menu): (Res<Play>, Res<Sound>, Res<Menu>),
    mut seen: Local<Option<(u32, Sound)>>,
    mut overlay: ResMut<Overlay>,
) {
    let now = (play.speed, *sound);
    let before = seen.replace(now);
    if *menu != Menu::Playing || before.is_none_or(|before| before == now) {
        return;
    }
    if before.is_some_and(|(speed, _)| speed != now.0) {
        overlay.show(format!("Bots play at {}x.", now.0));
    } else {
        overlay.show(match *sound {
            Sound::On => "Sound on.",
            Sound::NoMusic => "No music.",
            Sound::Off => "Sound off.",
        });
    }
}

/// Takes the frame's time off what is shown, or all of it once something that
/// stays open takes its place.
pub(in crate::game) fn count_down(time: Res<Time>, open: Res<Open>, mut overlay: ResMut<Overlay>) {
    if !overlay.left.is_zero() {
        let gone = if open.is_open() {
            overlay.left
        } else {
            time.delta()
        };
        overlay.left = overlay.left.saturating_sub(gone);
    }
}

/// A line in the box.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::game) struct Said {
    pub text: String,
    pub is_bright: bool,
    /// Whether it is a table's, whose columns its spaces keep.
    pub is_table: bool,
}

impl Said {
    pub fn new(text: impl Into<String>, is_bright: bool) -> Self {
        Self {
            text: text.into(),
            is_bright,
            is_table: false,
        }
    }
}

/// What the box says now, and the face beside it if it has one: the pause box's
/// rows with the chosen one between marks, the text that passes, the report while
/// it is out, or what happened to the trader before their turn.
fn said(overlay: &Overlay, open: Open, play: &Play, is_muted: bool) -> (Vec<Said>, Option<Face>) {
    match open {
        Open::Manual { .. } | Open::Settings(_) | Open::Online(_) => (Vec::new(), None),
        Open::Pause(chosen) => {
            let rows = pause::rows(play).into_iter().enumerate();
            let row = |(at, row): (usize, pause::Row)| {
                Said::new(hud::marked(row.name(is_muted), at == chosen), at == chosen)
            };
            (rows.map(row).collect(), None)
        }
        Open::Nothing => {
            if let Some(text) = overlay.text() {
                return (vec![Said::new(text, true)], None);
            }
            // One is for an uprising and the other for a turn.
            let mut lines = report::lines(play);
            lines.extend(news::card(play));
            let face = news::befell(play).map(|turn| Face {
                who: Who::Cat(play.cat(turn.seat)),
                are_ears_back: !news::is_good_news(turn),
            });
            (lines, face)
        }
    }
}

/// What was last drawn: the box changes only when one of these does.
type Drawn = Option<(Layout, Vec<Said>, Option<Face>)>;

/// Puts the box in the middle of the world view while it has something to say:
/// as terminal text, whose camera a large window turns off, and in a large
/// window in our letters too. With a face it is a picture in every window, which
/// terminal text goes over.
pub(in crate::game) fn draw(
    (overlay, open, play): (Res<Overlay>, Res<Open>, Res<Play>),
    (art, screen, online): (Res<Art>, Res<Screen>, Res<Online>),
    mut drawn: Local<Drawn>,
    boxed: Single<(&mut Boxed, Drawing)>,
) {
    let (said, face) = said(&overlay, *open, &play, online.is_muted());
    let layout = screen.0.filter(|_| !said.is_empty());
    let now = layout.map(|layout| (layout, said, face));
    if *drawn == now {
        return;
    }
    *drawn = now;
    let (mut hung, (mut written, mut widget, mut area, mut sprite, mut transform)) =
        boxed.into_inner();
    let Some((layout, said, face)) = &*drawn else {
        area.set_if_neq(UiArea::Fixed(NOWHERE));
        sprite.rows.clear();
        hung.0 = None;
        return;
    };
    let (width, height) = layout.pixels();
    sprite.rows = match (face, layout.is_large()) {
        (Some(_), _) => beside::rows(said, layout),
        (None, true) => lettered(said, width * 2 / 3),
        (None, false) => Vec::new(),
    };
    let size = sprite::size(&sprite.rows);
    let at = ((width - size.0) / 2, height.saturating_sub(size.1) / 2);
    let at = (at.0 as f32, at.1 as f32);
    transform.set_if_neq(layout.place(at, size, OVERLAY_Z));
    hung.0 = face.map(|face| Hung {
        face,
        at,
        z: OVERLAY_Z + 1.0,
        frame: None,
        is_crowned: false,
    });
    let cells = if face.is_some() {
        let lines = beside::lines(said);
        let cells = beside::cells(lines.len(), at.0, layout.world);
        written.write(lines, &mut widget, |text| text.style(hud::ON_BLACK));
        cells
    } else {
        written.write(lines(said), &mut widget, |text| hud::boxed(text).centered());
        cells(said, layout.world)
    };
    area.set_if_neq(UiArea::Fixed(cells));
    sprite.palette = vec![
        (TEXT, art.menu.prompt.into()),
        (EDGE, art.menu.dim.into()),
        (INSIDE, Color::Rgb(0, 0, 0)),
    ];
}

/// The cells a box of terminal text covers, in the middle of `world`.
///
/// shortcut: a line that is wider than the world view is cut by the box, until
/// a text needs more.
fn cells(said: &[Said], world: Rect) -> Rect {
    let widest = said.iter().map(|line| line.text.len()).max().unwrap_or(0);
    let size = (
        (widest as u16 + 4).min(world.width),
        (said.len() as u16 + 2).min(world.height),
    );
    Rect::new(
        world.x + (world.width - size.0) / 2,
        world.y + (world.height - size.1) / 2,
        size.0,
        size.1,
    )
}

/// The box's lines as terminal text.
fn lines(said: &[Said]) -> Vec<Line<'static>> {
    let line = |said: &Said| line(said.text.clone(), said.is_bright);
    said.iter().map(line).collect()
}

fn line(text: String, is_bright: bool) -> Line<'static> {
    if is_bright {
        Line::from(text)
    } else {
        Line::styled(text, Style::new().fg(Color::DarkGray))
    }
}

/// What is said in our letters, over as many lines as `most` pixels make it.
fn in_letters(said: &Said, most: usize) -> impl Iterator<Item = Vec<String>> {
    let ink = if said.is_bright { TEXT } else { EDGE };
    let lines = if said.is_table {
        vec![letters::in_columns(&said.text)]
    } else {
        let lines = letters::wrapped(&said.text, most).into_iter();
        lines.map(|line| letters::rows(&line)).collect()
    };
    lines.into_iter().map(move |rows| letters::inked(rows, ink))
}

/// The box's lines in our letters, each over as many rows as `most` pixels
/// make it, in a box with an edge.
fn lettered(said: &[Said], most: usize) -> Vec<String> {
    let lines: Vec<_> = said.iter().flat_map(|it| in_letters(it, most)).collect();
    let width = lines.iter().map(|rows| rows[0].len()).max().unwrap_or(0) + 8;
    let inside = |row: String| {
        let row = row.replace(CLEAR, &INSIDE.to_string());
        format!("{EDGE}{row}{EDGE}")
    };
    let blank = || inside(CLEAR.to_string().repeat(width));
    let mut rows = vec![EDGE.to_string().repeat(width + 2), blank(), blank()];
    for line in lines {
        rows.extend(letters::centred(line, width).into_iter().map(inside));
        rows.push(blank());
    }
    rows.extend([blank(), EDGE.to_string().repeat(width + 2)]);
    rows
}

pub(in crate::game) fn install(app: &mut App) {
    app.init_resource::<Overlay>();
    app.add_systems(Startup, spawn.after(hud::spawn));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_box_has_an_edge_and_its_text_in_the_middle() {
        let rows = lettered(&[Said::new("A", true)], 100);
        // An edge and two rows of inside over and under the text.
        assert_eq!(rows.len(), 3 + 6 + 2);
        assert!(rows.iter().all(|row| row.len() == rows[0].len()));
        assert!(rows[0].chars().all(|ink| ink == EDGE));
        assert_eq!(rows[3], "dkkkkkbbbbkkkkkd");
        assert_eq!(
            lettered(&[Said::new("A A A A", true)], 20).len(),
            3 + 2 * 6 + 2,
            "two lines"
        );
    }
}
