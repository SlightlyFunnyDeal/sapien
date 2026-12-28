//! The bands above and below the world view in a large window, where the
//! lines of text are two rows of our own letters each.

use bevy_app::{App, Startup};
use bevy_ecs::prelude::{
    Commands, Component, DetectChanges, DetectChangesMut, Query, Res, Single, With, Without,
};
use bevy_transform::components::Transform;
use plurimus::bevy_camera::Camera;
use plurimus::bevy_camera::visibility::RenderLayers;
use plurimus::ratatui_core::layout::Rect;
use plurimus::ratatui_core::style::Color;
use plurimus::render::TerminalCamera;
use plurimus::sprite::PixelBlock;

use super::art::Art;
use super::hud::{self, NOWHERE, TextCamera};
use super::layout::{Layout, Screen, placed};
use super::letters::{self, HEIGHT, centred, icon, inked, joined, rows, spread, wrapped};
use super::look::Look;
use super::menu::{self, Below, Menu};
use super::news::News;
use super::pause::Open;
use super::play::{Play, SEAT};
use super::shelf::Storage;
use super::sprite::CLEAR;
use super::words;
use crate::sim::Suit;

/// The band above the world view or the one below it.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::game) enum Band {
    Top,
    Bottom,
}

/// The letters a band shows, and what they say, in a band so wide.
#[derive(Component, Debug)]
pub(in crate::game) struct Lettering {
    pub band: Band,
    says: (Vec<Text>, Suit, u16),
}

/// What letters are drawn in: the phase, what is said less loudly, and whoever
/// the bottom band speaks for.
const BRIGHT: char = 'b';
const DIM: char = 'd';
const SUIT: char = 's';
/// The goods' icons, in the order of the goods.
const GOODS: [char; 4] = ['1', '2', '3', '4'];

/// How many pixels a band is tall: two rows of letters, each with a gap.
const PIXELS: usize = 2 * (HEIGHT + 1);

impl Band {
    const ALL: [Self; 2] = [Self::Top, Self::Bottom];

    /// Each band is drawn by its own camera, which sees only this layer.
    fn layer(self) -> RenderLayers {
        RenderLayers::layer(5 + self as usize)
    }

    fn area(self, layout: &Layout) -> Rect {
        match self {
            Self::Top => layout.top,
            Self::Bottom => layout.bottom,
        }
    }
}

fn spawn(mut commands: Commands) {
    for (order, band) in (-2..).zip(Band::ALL) {
        let layer = band.layer();
        commands.spawn((band, hud::sprite_camera(order, layer.clone())));
        let sprite = (PixelBlock::default(), Transform::default());
        let lettering = Lettering {
            band,
            says: (Vec::new(), Suit::Red, 0),
        };
        commands.spawn((lettering, sprite, layer));
    }
}

/// Puts each band's camera over its cells in a large window, and turns it off
/// in any other. A large window has no terminal text, so the camera that
/// draws it is off there.
pub(in crate::game) fn frame(
    screen: Res<Screen>,
    mut cameras: Query<(&Band, &mut TerminalCamera, &mut Camera), Without<TextCamera>>,
    mut text: Single<&mut Camera, With<TextCamera>>,
) {
    if !screen.is_changed() {
        return;
    }
    let large = screen.0.filter(Layout::is_large);
    text.is_active = large.is_none();
    for (band, mut area, mut camera) in &mut cameras {
        camera.is_active = large.is_some();
        *area = TerminalCamera::Fixed(large.map_or(NOWHERE, |layout| band.area(&layout)));
    }
}

/// One line's worth of what a band says, before it is drawn in letters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::game) enum Text {
    Bright(String),
    /// In the colour of whoever says it, over as many rows as it needs.
    Said(String),
    /// As bright as the first, with only so many of its letters there yet.
    Typed(&'static str, usize),
    /// Credits, and how many of each good there is.
    Purse(i32, Vec<i32>),
}

/// Writes each band again when what it says changes.
pub(in crate::game) fn draw(
    (play, news, look, art): (Res<Play>, Res<News>, Res<Look>, Res<Art>),
    (menu, below): (Res<Menu>, Below),
    (screen, open, storage): (Res<Screen>, Res<Open>, Res<Storage>),
    mut bands: Query<(&mut Lettering, &mut PixelBlock, &mut Transform)>,
) {
    let Some(layout) = screen.0.filter(Layout::is_large) else {
        return;
    };
    for (mut lettering, mut sprite, mut transform) in &mut bands {
        let area = lettering.band.area(&layout);
        let (texts, suit) = match (lettering.band, *menu) {
            (Band::Top, Menu::Playing) => {
                let holding = play.view().colony.holding(SEAT);
                let goods = play.rules().goods().zip(holding.stock);
                let stock = goods.map(|(_, units)| units).collect();
                let purse = Text::Purse(holding.credits, stock);
                let phase = words::phase(&play, *open);
                match words::acting(&play, *open) {
                    Some(seat) => (vec![Text::Said(phase), purse], play.cat(seat).suit),
                    None => (vec![Text::Bright(phase), purse], Suit::Red),
                }
            }
            (Band::Top, menu) => (vec![Text::Bright(menu::heading(menu).into())], Suit::Red),
            (Band::Bottom, Menu::Playing) => {
                let (seat, text) = words::message(&play, &news, &look, *open, !storage.is_stuck());
                (vec![Text::Said(text)], play.cat(seat).suit)
            }
            (Band::Bottom, Menu::Intro) => {
                let (line, typed) = below.intro.line();
                (vec![Text::Typed(line, typed)], Suit::Red)
            }
            (Band::Bottom, menu) => {
                let message = below.message(menu, *open, play.given());
                (vec![Text::Said(message)], menu.suit().unwrap_or_default())
            }
        };
        let says = (texts, suit, area.width);
        if lettering.says != says {
            sprite.rows = composed(&says.0, usize::from(area.width));
            sprite.palette = palette(&art, suit);
            lettering.says = says;
        }
        let size = (usize::from(area.width), PIXELS);
        transform.set_if_neq(placed(area, (0.0, 0.0), size, 0.0));
    }
}

/// What this client's trader has: credits, then each good's icon and how many.
fn purse(credits: i32, stock: &[i32]) -> Vec<String> {
    let mut parts = vec![inked(rows(&credits.to_string()), DIM)];
    for (index, units) in stock.iter().enumerate() {
        parts.push(rows(" "));
        parts.push(inked(icon(index), GOODS[index]));
        parts.push(inked(rows(&units.to_string()), DIM));
    }
    joined(parts)
}

/// The lines of `text` as wide as they will be, with only so many of its letters there.
fn typewritten(text: &str, typed: usize, width: usize) -> Vec<Vec<String>> {
    let mut left = typed;
    let line = |line: String| {
        let there = &line[..left.min(line.len())];
        // The space a line is broken at is a letter too.
        left = left.saturating_sub(line.len() + 1);
        inked(spread(there, "", letters::width(&line)), BRIGHT)
    };
    wrapped(text, width).into_iter().map(line).collect()
}

/// Two rows of letters, each in the middle of `width` pixels, or one alone in
/// the middle of the band.
fn composed(texts: &[Text], width: usize) -> Vec<String> {
    let lines: Vec<Vec<String>> = texts
        .iter()
        .flat_map(|text| match text {
            Text::Bright(text) => vec![inked(rows(text), BRIGHT)],
            Text::Said(text) => {
                let lines = wrapped(text, width).into_iter();
                lines.map(|line| inked(rows(&line), SUIT)).collect()
            }
            Text::Typed(text, typed) => typewritten(text, *typed, width),
            Text::Purse(credits, stock) => vec![purse(*credits, stock)],
        })
        .collect();
    debug_assert!(lines.len() <= 2, "a band holds two rows: {texts:?}");
    let lines = &lines[..lines.len().min(2)];
    let blank = CLEAR.to_string().repeat(width);
    let mut rows = vec![blank.clone(); (PIXELS - (HEIGHT + 1) * lines.len()) / 2];
    for line in lines {
        rows.push(blank.clone());
        rows.extend(centred(line.clone(), width));
    }
    rows.resize(PIXELS, blank);
    rows
}

fn palette(art: &Art, suit: Suit) -> Vec<(char, Color)> {
    let jobs = GOODS.into_iter().zip(&art.jobs);
    [
        (BRIGHT, art.menu.prompt.into()),
        (DIM, art.menu.dim.into()),
        (SUIT, art.suit(suit).colour.into()),
    ]
    .into_iter()
    .chain(jobs.map(|(ink, job)| (ink, job.colour.into())))
    .collect()
}

pub(in crate::game) fn install(app: &mut App) {
    app.add_systems(Startup, spawn);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::tests::contains;

    #[test]
    fn a_band_has_two_rows_in_its_middle_or_one_in_the_middle_of_it() {
        let bright = |text: &str| Text::Bright(text.into());
        let two = composed(&[bright("A"), bright("B")], 20);
        assert_eq!(two.len(), PIXELS);
        assert!(two.iter().all(|row| row.len() == 20));
        assert!(
            contains(&two[1..6], "A", BRIGHT, CLEAR) && contains(&two[7..12], "B", BRIGHT, CLEAR)
        );
        let one = composed(&[bright("A")], 20);
        assert_eq!(one[4][7..13], *".bbbb.");
        assert!(
            one[..4]
                .iter()
                .chain(&one[9..])
                .all(|row| !row.contains(BRIGHT))
        );
        assert_eq!(composed(&[bright("WIDE")], 8)[4].len(), 8);
    }

    #[test]
    fn typed_letters_stay_where_the_whole_line_has_them() {
        let text = "ONE BOX, OPEN";
        let whole = composed(&[Text::Typed(text, text.len())], 60);
        assert_eq!(
            whole,
            composed(
                &[Text::Bright("ONE BOX,".into()), Text::Bright("OPEN".into())],
                60
            )
        );
        for typed in 0..text.len() {
            let part = composed(&[Text::Typed(text, typed)], 60);
            let letters = |rows: &[String]| rows.concat().matches(BRIGHT).count();
            assert!(letters(&part) < letters(&whole));
            for (part, whole) in part.iter().zip(&whole) {
                let mut pixels = part.chars().zip(whole.chars());
                assert!(pixels.all(|(part, whole)| part == CLEAR || part == whole));
            }
        }
    }
}
