//! What people say to each other. Whoever speaks has their cat look in over the bottom
//! edge of the screen, whichever that is, with a bubble over it. In the waiting room the
//! cat is there already.

use std::time::Duration;

use bevy_app::{App, Startup};
use bevy_ecs::prelude::{
    Commands, Component, DetectChangesMut, Local, MessageWriter, Query, Res, ResMut, Resource,
    Single, With, Without,
};
use bevy_ecs::query::QueryData;
use bevy_time::Time;
use bevy_transform::components::Transform;
use plurimus::bevy_camera::Camera;
use plurimus::bevy_camera::visibility::RenderLayers;
use plurimus::bevy_input::keyboard::Key;
use plurimus::ratatui_core::layout::Rect;
use plurimus::ratatui_core::style::{Color, Style};
use plurimus::ratatui_core::text::Line;
use plurimus::render::TerminalCamera;
use plurimus::sprite::PixelBlock;
use plurimus::widget::UiArea;

use super::art::{Art, CAT_WALK};
use super::cue::{Cue, Effect};
use super::hud::{self, Drawing, NOWHERE};
use super::layout::{Layout, OVERLAY, Screen};
use super::letters::{self, Alphabet, INK};
use super::menu::Menu;
use super::online::Online;
use super::overlay::OVERLAY_Z;
use super::play::{Play, SEAT};
use super::sprite::{self, CLEAR, SpriteSize};
use super::{auction, lounge};
use crate::host::Phrase;
use crate::sim::{Cat, Mood, SEATS, SeatId};

/// How long a phrase shows.
const SHOWN: Duration = Duration::from_secs(3);
/// How much of a cat looks in: its head and shoulders without the tail, in columns and
/// rows of a halved sprite.
const HEAD: (usize, usize) = (6, 6);
/// How wide the text in a bubble gets, which leaves each its column of an auction: in
/// letters of the terminal's, and in pixels of ours.
const MOST: (usize, usize) = (22, 46);
/// How far our letters keep from the bubble's sides, and its lines from each other.
const PAD: usize = 3;
const LEADING: usize = 2;
/// What a bubble is drawn in. No part of a cat has this letter.
const BUBBLE: char = 'B';

/// Over every screen's art, and under the overlay's box.
const ASIDE_Z: f32 = OVERLAY_Z - 10.0;

/// The layer that only the phrases' camera shows.
const ASIDE: RenderLayers = RenderLayers::layer(9);

/// The camera that draws the phrases once more, over the terminal's text on a screen.
#[derive(Component, Debug)]
pub(in crate::game) struct AsideCamera;

/// Whoever speaks: a trader by their seat, or before a game one of the people there by
/// the order they came in.
#[derive(Component, Debug, PartialEq, Eq)]
pub(in crate::game) struct Speaker(pub usize);

/// What of a speaker covers the terminal's text.
#[derive(Component, Debug)]
pub(in crate::game) struct Cover(usize);

/// What everybody says now, and for how much longer.
#[derive(Resource, Debug, Default)]
pub(in crate::game) struct Talk([Option<(Phrase, Duration)>; SEATS]);

/// The phrase a key says. A terminal may not say which key a digit is on, only the
/// character.
pub(in crate::game) fn on(key: &Key) -> Option<Phrase> {
    let Key::Character(text) = key else {
        return None;
    };
    let at = text.parse::<usize>().ok()?.checked_sub(1)?;
    Phrase::ALL.get(at).copied()
}

/// How it is worded.
pub(in crate::game) const fn worded(phrase: Phrase) -> &'static str {
    match phrase {
        Phrase::Meow => "Meow.",
        Phrase::Adequate => "Adequate.",
        Phrase::Hurry => "Any day now.",
        Phrase::Halfway => "Meet me halfway.",
        Phrase::Mine => "That was mine.",
        Phrase::Away => "Litter box. Back soon.",
    }
}

/// Takes in what was said this frame, each in its speaker's voice, and forgets what was
/// said long enough ago. Of the others nothing is heard while they are muted.
pub(in crate::game) fn hear(
    (time, menu, play): (Res<Time>, Res<Menu>, Res<Play>),
    (mut online, mut talk): (ResMut<Online>, ResMut<Talk>),
    mut company: Local<(bool, usize)>,
    mut cues: MessageWriter<Cue>,
) {
    let is_playing = *menu == Menu::Playing;
    let (heard, own, count) = if is_playing {
        let heard = play.heard().iter();
        let heard = heard.map(|(seat, phrase)| (seat.0, *phrase)).collect();
        (heard, SEAT.0, SEATS)
    } else {
        let room = online.room().map(|room| (room.you, room.people.len()));
        let (own, count) = room.unwrap_or_default();
        (online.take_heard(), own, count)
    };
    let (was_playing, before) = std::mem::replace(&mut *company, (is_playing, count));
    // When somebody leaves the waiting room, whoever came after them has a new number.
    if is_playing != was_playing || count < before {
        *talk = Talk::default();
    }
    let is_heard = |at: usize| at == usize::from(own) || !online.is_muted();
    for (at, word) in talk.0.iter_mut().enumerate() {
        *word = word.and_then(|(phrase, left)| {
            let left = left.saturating_sub(time.delta());
            (is_heard(at) && !left.is_zero()).then_some((phrase, left))
        });
    }
    for (who, phrase) in heard {
        let at = usize::from(who);
        let Some(cat) = cat(at, &play, &online, *menu) else {
            continue;
        };
        if is_heard(at) {
            talk.0[at] = Some((phrase, SHOWN));
            let side = if who == own { SEAT } else { SeatId(1) };
            cues.write(Cue::by(side, Effect::Call(cat.race)));
        }
    }
}

/// What of a cat looks in.
pub(in crate::game) fn head(size: SpriteSize) -> impl Iterator<Item = String> {
    let (wide, tall) = (HEAD.0 * size.factor(), HEAD.1 * size.factor());
    let rows = size.rows(CAT_WALK[0]).into_iter().take(tall);
    rows.map(move |row| row[..wide].to_owned())
}

/// The cat of whoever has this number.
fn cat(at: usize, play: &Play, online: &Online, menu: Menu) -> Option<Cat> {
    if menu == Menu::Playing {
        return Some(play.cat(SeatId(at as u8)));
    }
    Some(online.room()?.people.get(at)?.cat)
}

/// A phrase, and where it is drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::game) struct Aside {
    phrase: Phrase,
    /// The cat that looks in, where it isn't there already.
    cat: Option<Cat>,
    /// The middle of its foot, in pixels as drawn.
    foot: (usize, usize),
}

impl Aside {
    /// The lines of its text.
    fn lines(&self, size: SpriteSize) -> Vec<String> {
        let text = worded(self.phrase);
        match size {
            SpriteSize::Full => Alphabet::Print.wrapped(text, MOST.1),
            SpriteSize::Half => letters::broken(text, |line| line.len() <= MOST.0),
        }
    }

    /// The bubble with a point at its foot. In a small window it has room for `lines` of
    /// the terminal's text.
    fn bubble(lines: &[String], size: SpriteSize) -> Vec<String> {
        let inside: Vec<String> = match size {
            SpriteSize::Full => {
                let gap = || vec![String::new(); LEADING];
                let lines = lines.iter().map(|line| Alphabet::Print.rows(line));
                let mut rows: Vec<_> = lines.flat_map(|rows| [gap(), rows].concat()).collect();
                // Its edge is as thick as a point is wide.
                rows.remove(0);
                rows.push(String::new());
                rows
            }
            SpriteSize::Half => {
                let line = |line: &String| [CLEAR.to_string().repeat(line.len()), String::new()];
                lines.iter().flat_map(line).collect()
            }
        };
        let pad = if size == SpriteSize::Full { PAD } else { 1 };
        let width = inside.iter().map(String::len).max().unwrap_or(0) + 2 * pad;
        let painted = letters::centred(inside, width).into_iter();
        let painted = painted.map(|row| row.replace(CLEAR, &BUBBLE.to_string()));
        let edge = || BUBBLE.to_string().repeat(width - 2);
        let point = vec![BUBBLE.to_string().repeat(size.factor()); size.factor()];
        let mut rows = vec![edge()];
        rows.extend(painted);
        rows.push(edge());
        rows.extend(point);
        letters::centred(rows, width)
    }

    /// All of it, and the cells its text covers in a small window, both from the top left
    /// of the world view.
    fn drawn(&self, size: SpriteSize) -> (Vec<String>, (usize, usize), Rect) {
        let lines = self.lines(size);
        let mut rows = Self::bubble(&lines, size);
        // No phrase is so short that its bubble is not wider than a head.
        let width = rows[0].len();
        if self.cat.is_some() {
            rows.extend(head(size));
        }
        let rows = letters::centred(rows, width);
        let (left, top) = (
            self.foot.0.saturating_sub(width / 2),
            self.foot.1.saturating_sub(rows.len()),
        );
        let text = Rect::new(
            (left + 1) as u16,
            top.div_ceil(2) as u16,
            (width - 2) as u16,
            lines.len() as u16,
        );
        (rows, (left, top), text)
    }

    fn palette(&self, art: &Art) -> Vec<(char, Color)> {
        let [paper, ink] = art.whisper.paper(Mood::Calm);
        let mut palette = self.cat.map_or_else(Vec::new, |cat| art.cat_palette(cat));
        palette.extend([(BUBBLE, paper.into()), (INK, ink.into())]);
        palette
    }
}

/// What of `rows`, the first of which is `top` pixels down, fills whole cells. A camera
/// over another one replaces those, and would leave the other half of one black. A letter
/// without a colour in `palette` is as good as clear.
fn whole(rows: &[String], top: usize, palette: &[(char, Color)]) -> Vec<String> {
    let is_painted = |pixel: char| palette.iter().any(|(own, _)| *own == pixel);
    // An even row of the screen shares its cells with the one below it.
    let other_half = |at: usize| {
        let other = ((at + top) ^ 1).checked_sub(top);
        other.and_then(|at| rows.get(at)).map_or("", String::as_str)
    };
    let kept = |(at, row): (usize, &String)| {
        let others = other_half(at).chars().chain(std::iter::repeat(CLEAR));
        let pixel = |(own, other)| if is_painted(other) { own } else { CLEAR };
        row.chars().zip(others).map(pixel).collect()
    };
    rows.iter().enumerate().map(kept).collect()
}

/// What everybody says, and where.
fn asides(talk: &Talk, layout: &Layout, scene: (&Play, &Online, Menu)) -> [Option<Aside>; SEATS] {
    let (play, online, menu) = scene;
    std::array::from_fn(|at| {
        let (phrase, _) = talk.0[at]?;
        let cat = cat(at, play, online, menu)?;
        let is_playing = menu == Menu::Playing;
        let (x, y) = if is_playing {
            let middle = auction::middle(layout, SeatId(at as u8));
            (middle, layout.pixels().1 as f32)
        } else {
            lounge::over(layout, online.room()?, at)
        };
        Some(Aside {
            phrase,
            cat: is_playing.then_some(cat),
            // The terminal's text is on whole cells, which are two pixels tall.
            foot: (x as usize, y as usize / 2 * 2),
        })
    })
}

fn spawn(mut commands: Commands) {
    let camera = (AsideCamera, hud::sprite_camera(2, ASIDE));
    let camera = commands.spawn(camera).id();
    for at in 0..SEATS {
        let sprite = || (PixelBlock::default(), Transform::default());
        commands.spawn((Speaker(at), hud::unwritten(camera), sprite(), OVERLAY));
        commands.spawn((Cover(at), sprite(), ASIDE));
    }
}

/// What everybody says now, or nothing.
type Said = Option<(Layout, [Option<Aside>; SEATS])>;

/// Draws what is said, on whatever screen.
pub(in crate::game) fn draw(
    (talk, screen, art): (Res<Talk>, Res<Screen>, Res<Art>),
    (play, online, menu): (Res<Play>, Res<Online>, Res<Menu>),
    mut drawn: Local<Said>,
    camera: Single<(&mut Camera, &mut TerminalCamera), With<AsideCamera>>,
    (mut speakers, mut covers): (
        Query<(&Speaker, Drawing)>,
        Query<(&Cover, &mut PixelBlock, &mut Transform), Without<Speaker>>,
    ),
) {
    let scene = (&*play, &*online, *menu);
    let now = screen
        .0
        .map(|layout| (layout, asides(&talk, &layout, scene)));
    let now = now.filter(|(_, asides)| asides.iter().any(Option::is_some));
    if *drawn == now {
        return;
    }
    let small = now.as_ref().filter(|(layout, _)| !layout.is_large());
    let small = small.map(|(layout, _)| layout.world);
    let (mut camera, mut area) = camera.into_inner();
    camera.is_active = small.is_some();
    area.set_if_neq(TerminalCamera::Fixed(small.unwrap_or(NOWHERE)));
    *drawn = now;
    let aside = |at: usize| {
        let (layout, asides) = drawn.as_ref()?;
        Some((layout, asides[at].as_ref()?))
    };
    for (Speaker(at), drawing) in &mut speakers {
        write(aside(*at), &art, drawing);
    }
    for (Cover(at), mut sprite, mut transform) in &mut covers {
        sprite.rows.clear();
        if let Some((layout, aside)) = aside(*at).filter(|_| small.is_some()) {
            let (rows, (left, top), _) = aside.drawn(layout.sprites());
            sprite.palette = aside.palette(&art);
            sprite.rows = whole(&rows, top, &sprite.palette);
            *transform = placed(layout, (left, top), &rows);
        }
    }
}

fn placed(layout: &Layout, (left, top): (usize, usize), rows: &[String]) -> Transform {
    layout.place((left as f32, top as f32), sprite::size(rows), ASIDE_Z)
}

/// Draws one of them.
fn write(
    aside: Option<(&Layout, &Aside)>,
    art: &Art,
    (mut written, mut widget, mut cells, mut sprite, mut transform): <Drawing as QueryData>::Item<
        '_,
        '_,
    >,
) {
    sprite.rows.clear();
    cells.set_if_neq(UiArea::Fixed(NOWHERE));
    let Some((layout, aside)) = aside else {
        return;
    };
    let size = layout.sprites();
    let (rows, at, text) = aside.drawn(size);
    *transform = placed(layout, at, &rows);
    (sprite.rows, sprite.palette) = (rows, aside.palette(art));
    if size == SpriteSize::Half {
        cells.set_if_neq(UiArea::Fixed(text));
        let [paper, ink]: [Color; 2] = art.whisper.paper(Mood::Calm).map(Into::into);
        let lines = aside.lines(size).into_iter().map(Line::from).collect();
        written.write(lines, &mut widget, |text| {
            text.centered().style(Style::new().fg(ink).bg(paper))
        });
    }
}

pub(in crate::game) fn install(app: &mut App) {
    app.init_resource::<Talk>();
    app.add_systems(Startup, spawn);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cover_leaves_out_a_cell_of_which_only_half_is_painted() {
        let rows = ["ab.a", "a.ca", "aaaa"].map(String::from);
        let palette = [('a', Color::Red), ('b', Color::Blue)];
        // No colour is known for `c`.
        assert_eq!(whole(&rows, 4, &palette), ["a..a", "a..a", "...."]);
        assert_eq!(whole(&rows, 5, &palette), ["....", "a.ca", "a..a"]);
    }

    #[test]
    fn every_phrase_has_a_bubble_of_its_own_width() {
        for size in [SpriteSize::Half, SpriteSize::Full] {
            for phrase in Phrase::ALL {
                let foot = (100, 160);
                let aside = Aside {
                    phrase,
                    cat: Some(Cat::default()),
                    foot,
                };
                let (rows, (left, top), text) = aside.drawn(size);
                let width = rows[0].len();
                assert!(rows.iter().all(|row| row.len() == width));
                // An auction's columns are this far apart.
                assert!(width <= 28 * size.factor(), "{phrase:?} is {width} wide");
                assert_eq!((left + width / 2, top + rows.len()), foot);
                assert_eq!(aside.lines(size).join(" "), worded(phrase));
                let lines = aside.lines(size);
                assert!(size == SpriteSize::Full || lines.len() == usize::from(text.height));
            }
        }
    }
}
