//! The parade on the title: acts that walk by under the name one after
//! another, round and round. The first is always a human The Vet has been at,
//! driven by a cat with a prod.

mod props;

pub(in crate::game) use props::{BUBBLE, CLOTH, DOT, GRIP, LEAF, RING, SPARK, STEEL, WOOD};

use crate::sim::{Cat, Race, Suit, VIEW_WIDTH};

/// Where everyone's feet are, in the smallest view's pixels.
pub(in crate::game) const FEET: i32 = 52;
/// How wide the widest walker is, a cat on all fours, in the smallest view's
/// pixels.
const WIDEST: i32 = 12;
const CAT_WIDTH: i32 = 8;
const HUMAN_WIDTH: i32 = 7;
/// How far above the feet the chair's poles rest on the bearers' shoulders.
const POLES: i32 = 8;
/// How many ticks pass between one act leaving and the next coming in.
const BETWEEN: i32 = 24;
/// A prod jabs once in so many ticks, for the first few of them.
const JAB_EVERY: u64 = 40;
const JAB_FOR: u64 = 8;
/// How many ticks the escapee and the cat after him take to cross the view,
/// and how long it stays empty before they come back.
const DASH: i32 = 90;
const PAUSE: i32 = 30;

/// Someone in the parade.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::game) enum Walker {
    Cat(Cat),
    /// A cat that is carried, and stands still.
    Seated(Cat),
    /// A cat on all fours.
    Pouncing(Cat),
    /// A human The Vet has been at.
    Upgraded,
    Human,
    /// A human holding a chair's poles up over their head.
    Bearer,
}

/// Someone in the parade where they are now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::game) struct Placed {
    pub who: Walker,
    /// Their left edge.
    pub left: i32,
    /// How far above the others' feet theirs are.
    pub lift: i32,
    pub faces_left: bool,
    pub is_running: bool,
}

impl Placed {
    fn new(who: Walker, left: i32) -> Self {
        Self {
            who,
            left,
            lift: 0,
            faces_left: false,
            is_running: false,
        }
    }
}

/// Something carried, in the smallest view's pixels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::game) struct Prop {
    pub rows: Vec<String>,
    pub left: i32,
    pub top: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Prodded,
    Cast,
    Chained,
    /// A human running away, a cat after him, and back again.
    Escape,
    /// A Persian carried in a chair by four humans.
    Litter,
    /// A Siamese talking, and a human under its luggage.
    Porter,
    /// A cat after a sprig of catnip.
    Catnip,
}

/// The acts, in the order they walk.
const ACTS: [Kind; 7] = [
    Kind::Prodded,
    Kind::Cast,
    Kind::Chained,
    Kind::Escape,
    Kind::Litter,
    Kind::Porter,
    Kind::Catnip,
];

/// Who walks in an act, by how far each one's left edge is behind the
/// leader's, the `nth` time round choosing the cats.
fn line(kind: Kind, nth: u64) -> Vec<(Walker, i32)> {
    let cat = |by: u64| {
        let index = (nth + by) as usize;
        let race = Race::ALL[index % Race::ALL.len()];
        let suit = Suit::ALL[index % Suit::ALL.len()];
        Cat { race, suit }
    };
    let dressed = |race| Cat { race, ..cat(2) };
    match kind {
        Kind::Prodded => vec![(Walker::Upgraded, 0), (Walker::Cat(cat(0)), -14)],
        Kind::Cast => {
            let suits = Suit::ALL.into_iter().cycle();
            let everyone = Race::ALL.into_iter().zip(suits);
            let everyone = everyone.map(|(race, suit)| Walker::Cat(Cat { race, suit }));
            everyone.zip((0..).map(|nth| -12 * nth)).collect()
        }
        Kind::Chained => {
            let mut chained = vec![(Walker::Cat(cat(3)), 0)];
            chained.extend((1..=4).map(|nth| (Walker::Upgraded, 2 - 12 * nth)));
            chained.push((Walker::Cat(cat(6)), -60));
            chained
        }
        Kind::Escape => vec![(Walker::Human, 0), (Walker::Pouncing(cat(1)), -26)],
        Kind::Litter => vec![
            (Walker::Bearer, 0),
            (Walker::Bearer, -9),
            (Walker::Seated(dressed(Race::Persian)), -23),
            (Walker::Bearer, -36),
            (Walker::Bearer, -45),
        ],
        Kind::Porter => vec![
            (Walker::Cat(dressed(Race::Siamese)), 0),
            (Walker::Human, -18),
        ],
        Kind::Catnip => vec![(Walker::Pouncing(cat(5)), -18)],
    }
}

/// How many ticks an act lasts, the gap after it included.
fn length(kind: Kind) -> i32 {
    if kind == Kind::Escape {
        return 2 * DASH + PAUSE + BETWEEN;
    }
    let last = line(kind, 0).iter().map(|(_, behind)| *behind).min();
    VIEW_WIDTH + WIDEST - last.unwrap_or(0) + BETWEEN
}

/// The parade `ticks` after the title came up: who is walking and where, and
/// what they carry, all in the smallest view's pixels. Everyone walks a pixel
/// a tick, and runs two.
pub(in crate::game) fn at(ticks: u64) -> (Vec<Placed>, Vec<Prop>) {
    let round = ACTS.iter().map(|kind| length(*kind)).sum::<i32>() as u64;
    let (nth, mut along) = (ticks / round, (ticks % round) as i32);
    for kind in ACTS {
        if along < length(kind) {
            return act(kind, along, nth, ticks);
        }
        along -= length(kind);
    }
    (Vec::new(), Vec::new())
}

/// An act `along` ticks after it began.
fn act(kind: Kind, along: i32, nth: u64, ticks: u64) -> (Vec<Placed>, Vec<Prop>) {
    let line = line(kind, nth);
    if kind == Kind::Escape {
        return (escape(&line, along), Vec::new());
    }
    let lead = along - WIDEST;
    let placed = line
        .iter()
        .map(|(who, behind)| Placed::new(*who, lead + behind));
    let mut placed: Vec<Placed> = placed.collect();
    let props = match kind {
        Kind::Cast | Kind::Escape => Vec::new(),
        Kind::Prodded => prodded(&mut placed, ticks),
        Kind::Chained => {
            let last = placed.len() - 1;
            let paw = placed[last].left + CAT_WIDTH - 1;
            let behind = props::prod(paw, placed[last - 1].left, false, ticks);
            vec![props::chain(&placed), behind]
        }
        Kind::Litter => {
            placed[2].lift = POLES;
            let front = placed[0].left + HUMAN_WIDTH;
            vec![props::litter(placed[4].left, front, placed[2].left)]
        }
        Kind::Porter => porter(&mut placed, ticks),
        Kind::Catnip => catnip(&mut placed, lead, ticks),
    };
    (placed, props)
}

/// The escapee running right with the cat after him, then, after a while,
/// both running back left.
fn escape(line: &[(Walker, i32)], along: i32) -> Vec<Placed> {
    let back = along - DASH - PAUSE;
    if along >= DASH && back < 0 {
        return Vec::new();
    }
    let place = |(who, behind): &(Walker, i32)| {
        let placed = if along < DASH {
            Placed::new(*who, 2 * along - HUMAN_WIDTH + behind)
        } else {
            Placed {
                faces_left: true,
                ..Placed::new(*who, VIEW_WIDTH - 2 * back - behind)
            }
        };
        Placed {
            is_running: true,
            ..placed
        }
    };
    line.iter().map(place).collect()
}

/// The human jumps and shakes while the prod jabs him.
fn prodded(placed: &mut [Placed], ticks: u64) -> Vec<Prop> {
    let is_jab = ticks % JAB_EVERY < JAB_FOR;
    if is_jab {
        placed[0].lift = if (ticks / 2).is_multiple_of(2) { 3 } else { 2 };
    }
    let paw = placed[1].left + CAT_WIDTH - 1;
    vec![props::prod(paw, placed[0].left, is_jab, ticks)]
}

/// The porter staggers under the luggage while the Siamese talks.
fn porter(placed: &mut [Placed], ticks: u64) -> Vec<Prop> {
    let sway = [0, 1, 0, -1][(ticks / 5 % 4) as usize];
    let porter = &mut placed[1];
    porter.left += sway;
    porter.lift = (ticks / 3 % 2) as i32;
    let luggage = props::luggage(porter.left, FEET - 13 - porter.lift, sway);
    vec![luggage, props::bubble(placed[0].left + 5, FEET - 12, ticks)]
}

/// The cat leaps after the catnip, which bounces on just out of reach.
fn catnip(placed: &mut [Placed], lead: i32, ticks: u64) -> Vec<Prop> {
    let arc = |phase: u64, height: i32| {
        let phase = (phase % 16) as i32;
        phase * (16 - phase) * height / 64
    };
    placed[0].lift = arc(ticks, 8);
    placed[0].is_running = true;
    vec![props::sprig(lead, FEET - 3 - arc(ticks + 8, 4))]
}

#[cfg(test)]
mod tests;
