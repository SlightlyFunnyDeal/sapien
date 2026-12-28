//! What things look like: sprites from `assets/sprites` and colours from
//! `assets/art.ron`, both compiled in.

mod sprites;

pub(in crate::game) use sprites::*;

use bevy_app::App;
use bevy_ecs::prelude::Resource;
use plurimus::ratatui_core::style::Color;
use ron::error::SpannedError;
use serde::Deserialize;

use crate::sim::{Cat, Good, Mood, WorldId};

/// A colour as `art.ron` writes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub(in crate::game) struct Rgb(u8, u8, u8);

impl Rgb {
    /// A darker tone of the same colour, for a seam or a fold.
    pub fn shaded(self) -> Self {
        let darker = |channel: u8| channel / 4 * 3;
        Self(darker(self.0), darker(self.1), darker(self.2))
    }
}

impl From<Rgb> for Color {
    fn from(Rgb(red, green, blue): Rgb) -> Self {
        Self::Rgb(red, green, blue)
    }
}

/// The colours of a world's ground.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::game) struct Field {
    pub name: String,
    pub ground: Rgb,
    /// The tone its terrain marks take.
    pub mark: Rgb,
    /// What the colony's events make of the two, by letter.
    pub tones: Vec<(char, Rgb)>,
}

/// What a cat race looks like.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::game) struct Coat {
    pub name: String,
    pub eyes: Rgb,
    /// Each colour of its fur, and the letters of the parts of a cat's sprites
    /// that have it. A part without a colour doesn't show.
    pub fur: Vec<(Rgb, String)>,
}

/// A player colour.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::game) struct Suit {
    pub name: String,
    pub colour: Rgb,
}

/// A job's colour and hat.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::game) struct Job {
    pub name: String,
    pub colour: Rgb,
    /// Each colour of its hat, and the letters of the parts that have it.
    pub hat: Vec<(Rgb, String)>,
}

/// The colours of the bubble over a plot whose human plots.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::game) struct Whisper {
    pub dots: Rgb,
    /// By mood, from uneasy on.
    pub moods: [Rgb; 3],
}

impl Whisper {
    /// The colours of a bubble in this mood, and of what is in it.
    pub const fn paper(&self, mood: Mood) -> [Rgb; 2] {
        let [uneasy, angry, furious] = self.moods;
        let bubble = match mood {
            Mood::Calm | Mood::Uneasy => uneasy,
            Mood::Angry => angry,
            Mood::Furious => furious,
        };
        [bubble, self.dots]
    }

    /// The bubble's palette in this mood.
    pub fn palette(&self, mood: Mood) -> Vec<(char, Color)> {
        let [bubble, dots] = self.paper(mood);
        vec![('w', bubble.into()), ('k', dots.into())]
    }
}

/// The salvage beacon's colours.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::game) struct Beacon {
    pub mast: Rgb,
    pub lit: Rgb,
    pub dark: Rgb,
}

impl Beacon {
    /// Its palette with the lamp on or off, when no light shows round it.
    pub fn palette(&self, is_lit: bool) -> Vec<(char, Color)> {
        let mast = ('m', self.mast.into());
        if is_lit {
            vec![mast, ('l', self.lit.into()), ('r', self.lit.into())]
        } else {
            vec![mast, ('l', self.dark.into())]
        }
    }
}

/// The colours of the colony's events.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::game) struct SceneColours {
    /// The raiders' ships, on the sprite of the traders' own.
    pub raider: Vec<(char, Rgb)>,
    /// A crate, a sign and a mug.
    pub props: Vec<(char, Rgb)>,
}

/// The auction hall's colours.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::game) struct Hall {
    pub floor: Rgb,
    /// What parts the traders' columns.
    pub seam: Rgb,
    /// The foot of the wall.
    pub edge: Rgb,
    /// The line the store sells at.
    pub sells: Rgb,
    /// The line the store buys at.
    pub buys: Rgb,
    /// The time left, on every screen.
    pub clock: Rgb,
    pub text: Rgb,
}

/// The colours of the summary between rounds.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::game) struct SummaryColours {
    pub floor: Rgb,
    /// The title and the colony's total. Each trader's lines are in their suit.
    pub title: Rgb,
    /// The winner's crown.
    pub crown: Vec<(char, Rgb)>,
}

/// The colours of the title and the choices before a game.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::game) struct MenuColours {
    pub space: Rgb,
    pub stars: Rgb,
    /// The name.
    pub title: Rgb,
    /// The spark at the end of the parade's prod.
    pub spark: Rgb,
    /// The poles and cases the parade carries.
    pub wood: Rgb,
    /// What is marked in the menu and in the settings.
    pub prompt: Rgb,
    /// What isn't marked, and the edge of the settings' box.
    pub dim: Rgb,
    /// The inside of that box.
    pub panel: Rgb,
}

/// The manual's colours.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::game) struct Book {
    pub paper: Rgb,
    /// The edges of the pages under the open ones.
    pub edge: Rgb,
    /// Where the pages meet.
    pub fold: Rgb,
    pub cover: Rgb,
    /// What the cover says.
    pub gilt: Rgb,
    pub ink: Rgb,
    pub heading: Rgb,
    /// The page numbers.
    pub faint: Rgb,
}

/// What sets one human apart from the next.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::game) struct Look {
    pub hair: Rgb,
    pub skin: Rgb,
}

/// The humans' colours.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::game) struct Human {
    pub looks: Vec<Look>,
    /// Before they have a job.
    pub overalls: Rgb,
    /// An upgraded one's metal, its joints, and their eye.
    pub steel: Rgb,
    pub joint: Rgb,
    pub lens: Rgb,
}

/// The colours of a room.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::game) struct RoomColours {
    pub wall: Rgb,
    /// Where the panels of the wall meet.
    pub seam: Rgb,
    pub floor: Rgb,
    /// Where the floor meets the wall.
    pub edge: Rgb,
}

/// The colours of how the cats came to run things.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::game) struct StoryColours {
    /// The machine, by the letters of its sprite. Its lamps are the digits.
    pub machine: Vec<(char, Rgb)>,
    pub screen: Rgb,
    /// What it writes in.
    pub glow: Rgb,
    /// What lies under its lens.
    pub slide: Rgb,
    pub office: RoomColours,
    /// What is behind a cat in a photograph.
    pub backdrop: Rgb,
    /// The stamp of whoever will do.
    pub approved: Rgb,
    /// Whoever works in the office, by the letters of their sprite, but for what differs:
    /// their looks, a shirt and a tie.
    pub clerk: Vec<(char, Rgb)>,
    pub shirts: Vec<Rgb>,
    pub ties: Vec<Rgb>,
    /// Everything else, by the letters of the sprites.
    pub props: Vec<(char, Rgb)>,
}

impl StoryColours {
    /// The colour of a letter in [`Self::props`].
    pub fn prop(&self, letter: char) -> Rgb {
        let mut props = self.props.iter();
        let found = props.find(|(own, _)| *own == letter);
        found.expect("every letter of a sprite has a colour").1
    }
}

/// Every colour the game draws with.
#[derive(Resource, Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::game) struct Art {
    pub fields: Vec<Field>,
    /// By race, in the rules' order.
    pub races: Vec<Coat>,
    /// By suit, in the rules' order.
    pub suits: Vec<Suit>,
    pub jobs: Vec<Job>,
    /// The base's colours on the map, by the letters of its sprite.
    pub port: Vec<(char, Rgb)>,
    /// The colours of the sand over a buried plot, by the letters of its sprite.
    pub dune: Vec<(char, Rgb)>,
    /// The colours of a bowl of soup, by the letters of its sprite.
    pub bowl: Vec<(char, Rgb)>,
    /// Those of creepers and of lava.
    pub cover: Vec<(char, Rgb)>,
    /// The colours of the store in the auction hall, by the letters it is drawn
    /// in.
    pub store: Vec<(char, Rgb)>,
    pub whisper: Whisper,
    pub beacon: Beacon,
    pub scenes: SceneColours,
    /// The colours of a pounce's dust and of a ration tin, by letter.
    pub hunt: Vec<(char, Rgb)>,
    /// The ship's colours, by the letters of its sprite.
    pub ship: Vec<(char, Rgb)>,
    pub hall: Hall,
    /// The colours of the base's inside, by the letters it is drawn in.
    pub base: Vec<(char, Rgb)>,
    pub menu: MenuColours,
    /// The colours of a cushion's tassels and of what is brought to it, by letter.
    pub lounge: Vec<(char, Rgb)>,
    pub summary: SummaryColours,
    pub book: Book,
    pub human: Human,
    pub story: StoryColours,
    nose: Rgb,
    pub boots: Rgb,
}

impl Art {
    pub fn from_ron(text: &str) -> Result<Self, SpannedError> {
        ron::from_str(text)
    }

    /// The art the game ships with. Panics if `assets/art.ron` does not
    /// parse, which a test rules out.
    pub fn standard() -> Self {
        Self::from_ron(include_str!("../../assets/art.ron"))
            .expect("assets/art.ron parses, as its test checks")
    }

    /// The ground of a world. Panics without one for each, which a test rules out.
    pub fn field(&self, world: WorldId) -> &Field {
        &self.fields[world as usize]
    }

    /// A colour of the inside of the base, by its letter. Panics if it has
    /// none, which a test rules out.
    pub fn ink(&self, letter: char) -> Color {
        let found = self.base.iter().find(|(ink, _)| *ink == letter);
        found
            .expect("the base has a colour for each letter")
            .1
            .into()
    }

    /// The suit `cat` wears. Panics without one for each suit, which a test
    /// rules out.
    pub fn suit(&self, suit: crate::sim::Suit) -> &Suit {
        &self.suits[suit as usize]
    }

    /// The palette that colours `cat`: its suit and its fur. Panics without a
    /// coat for each race, which a test rules out.
    pub fn cat_palette(&self, cat: Cat) -> Vec<(char, Color)> {
        let (race, suit) = (&self.races[cat.race as usize], self.suit(cat.suit));
        let mut palette = vec![
            ('s', suit.colour.into()),
            ('u', suit.colour.shaded().into()),
            ('e', race.eyes.into()),
            ('n', self.nose.into()),
            ('k', self.boots.into()),
        ];
        palette.extend(parts(&race.fur));
        palette
    }
}

/// The palette that colours a human who looks like the `look`th, with this job
/// or without one yet. What The Vet replaces has letters of its own: first half the
/// face, an eye and an arm, then the legs, and then the rest of the face, the other
/// eye and the other arm. So has a hat, which is hair until there is a job.
pub(in crate::game) fn human_palette(
    art: &Art,
    look: usize,
    job: Option<Good>,
    upgrades: u8,
) -> Vec<(char, Color)> {
    let human = &art.human;
    let look = &human.looks[look % human.looks.len()];
    let job = job.map(|job| &art.jobs[job as usize]);
    let overalls = job.map_or(human.overalls, |job| job.colour);
    let from = |visit: u8, part: Rgb, plain: Rgb| {
        let is_there = upgrades >= visit;
        Color::from(if is_there { part } else { plain })
    };
    let mut palette = vec![
        ('h', look.hair.into()),
        ('s', look.skin.into()),
        ('p', from(1, human.steel, look.skin)),
        ('q', from(1, human.steel, overalls)),
        ('j', from(1, human.joint, overalls)),
        ('x', from(1, human.lens, art.boots)),
        ('l', from(2, human.steel, overalls)),
        ('n', from(2, human.joint, overalls)),
        ('f', from(3, human.steel, look.skin)),
        ('a', from(3, human.steel, overalls)),
        ('d', from(3, human.joint, overalls)),
        ('y', from(3, human.lens, art.boots)),
        ('e', art.boots.into()),
        ('c', overalls.into()),
        ('k', art.boots.into()),
        ('t', look.skin.shaded().into()),
        ('v', overalls.shaded().into()),
    ];
    match job {
        Some(job) => palette.extend(parts(&job.hat)),
        None => palette.extend(['o', 'i'].map(|part| (part, look.hair.into()))),
    }
    palette
}

/// A palette for sprites lettered by part, from each colour and its parts.
fn parts(colours: &[(Rgb, String)]) -> impl Iterator<Item = (char, Color)> {
    let colours = colours.iter();
    colours.flat_map(|(colour, parts)| parts.chars().map(|part| (part, (*colour).into())))
}

/// A list of `art.ron`'s colours as a sprite's palette.
pub(in crate::game) fn palette(colours: &[(char, Rgb)]) -> Vec<(char, Color)> {
    let colours = colours.iter();
    colours
        .map(|(ink, colour)| (*ink, (*colour).into()))
        .collect()
}

/// The same colours in grey, as bright as they were.
pub(in crate::game) fn grey(palette: Vec<(char, Color)>) -> Vec<(char, Color)> {
    let grey = |colour| match colour {
        Color::Rgb(red, green, blue) => {
            let light = (u32::from(red) * 30 + u32::from(green) * 59 + u32::from(blue) * 11) / 100;
            let light = light.min(255) as u8;
            Color::Rgb(light, light, light)
        }
        other => other,
    };
    palette
        .into_iter()
        .map(|(letter, colour)| (letter, grey(colour)))
        .collect()
}

pub(in crate::game) fn install(app: &mut App) {
    app.insert_resource(Art::standard());
}
