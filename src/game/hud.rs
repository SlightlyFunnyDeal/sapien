//! The text round the world view: the line above it, the line below it, and
//! the notice for a window that is too small.

use bevy_app::{App, Startup};
use bevy_ecs::prelude::{
    Bundle, Commands, Component, DetectChanges, Entity, Mut, Query, Res, Single, With,
};
use bevy_transform::components::Transform;
use plurimus::bevy_camera::visibility::RenderLayers;
use plurimus::bevy_camera::{Camera, Camera2d, ClearColorConfig};
use plurimus::ratatui_core::layout::{Constraint, Rect};
use plurimus::ratatui_core::style::{Color, Modifier, Style};
use plurimus::ratatui_core::text::{Line, Span};
use plurimus::ratatui_widgets::block::Block;
use plurimus::ratatui_widgets::paragraph::Paragraph;
use plurimus::render::TerminalCamera;
use plurimus::sprite::PixelBlock;
use plurimus::terminal::TerminalSize;
use plurimus::widget::{UiArea, UiCamera, UiWidget};

use super::art::Art;
use super::layout::{MINIMUM, Screen};
use super::look::Look;
use super::menu::{self, Below, Menu};
use super::news::News;
use super::pause::Open;
use super::play::Play;
use super::shelf::Storage;
use super::title::NAME;
use super::words;
use crate::sim::Suit;

const NOTICE: (u16, u16) = (44, 6);
/// Where a widget goes to stay undrawn: plurimus skips an empty area.
pub(in crate::game) const NOWHERE: Rect = Rect::ZERO;
/// The way out of a window that is too small. Quitting a page loads it again,
/// and its letters are then sized for the window.
const WAY_OUT: &str = if cfg!(target_arch = "wasm32") {
    "Press Ctrl+C to load the page again to fit."
} else {
    "Make it larger, or press Ctrl+C to quit."
};

const DIM: Style = Style::new().fg(Color::DarkGray);
/// Text in a box over the screen.
pub(in crate::game) const ON_BLACK: Style = Style::new().fg(Color::White).bg(Color::Black);

/// A line of text, and which side of the world view it is on.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::game) enum TextLine {
    Top,
    Bottom,
}

/// What a line says now, so it is only written again when that changes.
#[derive(Component, Debug, Default, PartialEq, Eq)]
pub(in crate::game) struct Words {
    left: String,
    /// In the middle of the top line. The bottom one has none.
    other: String,
    /// The suit whose colour the line's own words are in: the bottom line's
    /// message, or the top line's phase in a turn.
    suit: Option<Suit>,
    /// How wide the window is.
    width: u16,
}

/// The notice for a window that is too small.
#[derive(Component, Debug)]
pub(in crate::game) struct Notice;

/// The camera that draws text over the art, for every screen.
#[derive(Component, Debug)]
pub(in crate::game) struct TextCamera;

/// The camera that draws the text of whatever lies over a screen, over that
/// screen's own.
#[derive(Component, Debug)]
pub(in crate::game) struct OverCamera;

/// A camera for terminal text over the whole window. Text cells replace the
/// art under them, so text keeps to its own rectangles and the camera clears
/// nothing.
fn text_camera(order: isize) -> impl Bundle {
    let camera = Camera {
        order,
        clear_color: ClearColorConfig::None,
        ..Camera::default()
    };
    (TerminalCamera::Full, camera)
}

/// A camera for the sprites on `layer`, over or under others by its `order`. It clears
/// nothing, and is off until it is given its cells.
// With a colour to clear to, a window of more than 65,535 cells breaks up: ratatui's
// `Buffer::merge` counts them in 16 bits.
pub(in crate::game) fn sprite_camera(order: isize, layer: RenderLayers) -> impl Bundle {
    let camera = Camera {
        order,
        is_active: false,
        clear_color: ClearColorConfig::None,
        ..Camera::default()
    };
    (TerminalCamera::Fixed(NOWHERE), Camera2d, camera, layer)
}

pub(in crate::game) fn spawn(mut commands: Commands) {
    let camera = commands.spawn((TextCamera, text_camera(1))).id();
    commands.spawn((OverCamera, text_camera(4)));
    // The first frame writes the lines, and the first layout gives each its
    // cells.
    for line in [TextLine::Top, TextLine::Bottom] {
        commands.spawn((
            line,
            Words::default(),
            UiWidget::default(),
            UiCamera(camera),
        ));
    }
    commands.spawn((
        Notice,
        UiWidget::default(),
        UiCamera(camera),
        UiArea::Fixed(NOWHERE),
    ));
}

/// Turns the camera over the text on only while a small window has something for
/// it to draw, as each camera costs a frame the whole window.
pub(in crate::game) fn rest(
    screen: Res<Screen>,
    over: Single<(Entity, &mut Camera), With<OverCamera>>,
    widgets: Query<(&UiCamera, &UiArea)>,
) {
    let (own, mut camera) = over.into_inner();
    let is_small = screen.0.is_some_and(|layout| !layout.is_large());
    let is_needed = is_small
        && widgets
            .iter()
            .any(|(UiCamera(camera), area)| *camera == own && *area != UiArea::Fixed(NOWHERE));
    if camera.is_active != is_needed {
        camera.is_active = is_needed;
    }
}

/// Puts both lines where the layout has them, or nowhere while the window is
/// too small.
pub(in crate::game) fn arrange(screen: Res<Screen>, mut lines: Query<(&TextLine, &mut UiArea)>) {
    if !screen.is_changed() {
        return;
    }
    for (line, mut area) in &mut lines {
        *area = UiArea::Fixed(match (line, screen.0) {
            (TextLine::Top, Some(layout)) => layout.top,
            (TextLine::Bottom, Some(layout)) => layout.bottom,
            (_, None) => NOWHERE,
        });
    }
}

impl TextLine {
    fn words(self, play: &Play, (news, look): (&News, &Look), open: Open, is_kept: bool) -> Words {
        match self {
            Self::Top => Words {
                left: words::purse(play),
                other: words::phase(play, open),
                suit: words::acting(play, open).map(|seat| play.cat(seat).suit),
                ..Words::default()
            },
            Self::Bottom => {
                let (speaker, left) = words::message(play, news, look, open, is_kept);
                Words {
                    left,
                    suit: Some(play.cat(speaker).suit),
                    ..Words::default()
                }
            }
        }
    }

    /// What the line says before a game, on the title or a choice.
    fn menu_words(self, menu: Menu, message: impl FnOnce() -> String) -> Words {
        let (left, other) = match self {
            Self::Top => (String::new(), menu::heading(menu)),
            Self::Bottom => (message(), ""),
        };
        Words {
            left,
            other: other.into(),
            suit: menu.suit(),
            ..Words::default()
        }
    }

    fn paint(self, words: &Words, art: &Art) -> UiWidget {
        let (left, other) = (words.left.clone(), words.other.clone());
        let bold = Style::new().add_modifier(Modifier::BOLD);
        let colour = words.suit.map(|suit| art.suit(suit).colour.into());
        let mine = Style::new().fg(colour.unwrap_or(Color::Reset));
        let phase = colour.map_or(bold, |colour| bold.fg(colour));
        UiWidget::new(match self {
            Self::Top => {
                // In the middle, or right of a purse that comes so far.
                let middle = usize::from(words.width).saturating_sub(other.len()) / 2;
                let from = middle.max(left.len() + 2);
                let left = Span::styled(format!("{left:<from$}"), DIM);
                Block::new().title(Line::from(vec![left, Span::styled(other, phase)]))
            }
            Self::Bottom => Block::new().title(Line::styled(left, mine)),
        })
    }
}

/// What a piece of text says now, so it is only written again when that
/// changes.
#[derive(Component, Debug, Default)]
pub(in crate::game) struct Written(Vec<Line<'static>>);

impl Written {
    /// Says `text`, dressed by `paint`.
    pub fn write(
        &mut self,
        text: Vec<Line<'static>>,
        widget: &mut Mut<UiWidget>,
        paint: impl FnOnce(Paragraph<'static>) -> Paragraph<'static>,
    ) {
        if self.0 != text {
            **widget = UiWidget::new(paint(Paragraph::new(text.clone())));
            self.0 = text;
        }
    }
}

/// What draws a piece of text: terminal text and its cells, or our letters and
/// where they are.
pub(in crate::game) type Drawing = (
    &'static mut Written,
    &'static mut UiWidget,
    &'static mut UiArea,
    &'static mut PixelBlock,
    &'static mut Transform,
);

/// A piece of text that is not shown yet.
pub(in crate::game) fn unwritten(camera: Entity) -> impl Bundle {
    (
        Written::default(),
        UiWidget::default(),
        UiCamera(camera),
        UiArea::Fixed(NOWHERE),
    )
}

/// A row of a menu, with a mark each side of the one that is chosen.
pub(in crate::game) fn marked(name: &str, is_chosen: bool) -> String {
    if is_chosen {
        format!("> {name} <")
    } else {
        name.into()
    }
}

/// Puts text in a solid box.
pub(in crate::game) fn boxed(text: Paragraph<'static>) -> Paragraph<'static> {
    text.style(ON_BLACK).block(Block::bordered())
}

/// Writes both lines again when what they say changes.
pub(in crate::game) fn write_lines(
    (play, art, storage): (Res<Play>, Res<Art>, Res<Storage>),
    (news, look, open): (Res<News>, Res<Look>, Res<Open>),
    (menu, below, screen): (Res<Menu>, Below, Res<Screen>),
    mut lines: Query<(&TextLine, &mut Words, &mut UiWidget)>,
) {
    let width = screen.0.map_or(0, |layout| layout.top.width);
    for (line, mut words, mut widget) in &mut lines {
        let said = match *menu {
            Menu::Playing => line.words(&play, (&news, &look), *open, !storage.is_stuck()),
            menu => line.menu_words(menu, || below.message(menu, *open, play.given())),
        };
        let now = Words { width, ..said };
        if *words != now {
            *widget = line.paint(&now, &art);
            *words = now;
        }
    }
}

/// Shows the notice while the window is too small.
pub(in crate::game) fn update_notice(
    size: Res<TerminalSize>,
    screen: Res<Screen>,
    mut notices: Query<(&mut UiWidget, &mut UiArea), With<Notice>>,
) {
    if !size.is_changed() {
        return;
    }
    for (mut widget, mut area) in &mut notices {
        if screen.0.is_some() {
            *area = UiArea::Fixed(NOWHERE);
            continue;
        }
        *area = UiArea::Fixed(
            size.rect()
                .centered(Constraint::Length(NOTICE.0), Constraint::Length(NOTICE.1)),
        );
        let text = format!(
            "The window is too small.\n{NAME} needs {} x {} cells.\n\
             This one has {} x {}.\n{WAY_OUT}",
            MINIMUM.0, MINIMUM.1, size.cols, size.rows
        );
        *widget = UiWidget::new(boxed(Paragraph::new(text).centered()));
    }
}

pub(in crate::game) fn install(app: &mut App) {
    app.add_systems(Startup, spawn);
}
