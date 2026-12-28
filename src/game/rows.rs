//! Rows of a menu one under the other, with one of them marked: values that arrows
//! change, text that is typed, and things to do.

use super::hud;
use super::letters::{self, Alphabet};

/// How many cells a value's name has in a small window, and the value.
const NAME_ROOM: usize = 13;
const VALUE_ROOM: usize = 14;
/// How many cells a text has there, and how many pixels of our letters its name and
/// itself have in a large one. An IPv6 address fits.
const TEXT_ROOM: usize = 48;
const TEXT_WIDTHS: (usize, usize) = (62, 162);

/// One of the rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::game) enum Row {
    /// Room between two others.
    Gap,
    /// Something to do.
    Deed(&'static str),
    /// What is changed, and its value.
    Turned(&'static str, String),
    /// What is typed, and the text so far.
    Typed(&'static str, String),
}

/// All of them, and which is marked, gaps not counted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::game) struct Rows {
    pub all: Vec<Row>,
    pub marked: usize,
}

impl Rows {
    /// Each row, and whether it is the marked one.
    fn each(&self) -> impl Iterator<Item = (&Row, bool)> {
        self.all.iter().scan(0, |at, row| {
            let is_marked = *row != Row::Gap && *at == self.marked;
            *at += usize::from(*row != Row::Gap);
            Some((row, is_marked))
        })
    }

    /// The rows as terminal text, each with whether it is marked.
    pub fn written(&self) -> Vec<(String, bool)> {
        let written = self.each().map(|(row, is_marked)| {
            let text = match row {
                Row::Gap => String::new(),
                Row::Deed(name) => hud::marked(name, is_marked),
                Row::Turned(name, value) => {
                    let (left, right) = arrows(is_marked);
                    format!("{name:<NAME_ROOM$}{left}{value:^VALUE_ROOM$}{right}")
                }
                Row::Typed(name, text) => {
                    let text = end(text, is_marked, |text| text.len() <= TEXT_ROOM);
                    format!("{name:<NAME_ROOM$}{text:<TEXT_ROOM$}")
                }
            };
            (text, is_marked)
        });
        written.collect()
    }

    /// The rows in our letters, each with how far down it is and whether it is marked.
    /// Each is `pitch` under the one before, and the gaps share what is left when the
    /// last is `deep` under the first.
    pub fn lettered(&self, pitch: usize, deep: usize) -> Vec<(usize, Vec<String>, bool)> {
        let gaps = self.all.iter().filter(|row| **row == Row::Gap).count();
        let rows = self.all.len() - gaps;
        let gap = deep.saturating_sub(rows.saturating_sub(1) * pitch) / gaps.max(1);
        let (mut lettered, mut down) = (Vec::new(), 0);
        for (row, is_marked) in self.each() {
            let rows = match row {
                Row::Gap => {
                    down += gap;
                    continue;
                }
                Row::Deed(name) => letters::rows(&hud::marked(name, is_marked)),
                Row::Turned(name, value) => turned(name, value, is_marked),
                Row::Typed(name, text) => typed(name, text, is_marked),
            };
            lettered.push((down, rows, is_marked));
            down += pitch;
        }
        lettered
    }
}

/// A value in our letters: its name at the left of its room and itself in the middle of
/// its own, so the arrows stay put.
fn turned(name: &str, value: &str, is_marked: bool) -> Vec<String> {
    let (left, right) = arrows(is_marked);
    let name_room = letters::width("DIFFICULTY") + 28;
    let value_room = letters::width("PENAL COLONY") + 8;
    let name = letters::rows(name).into_iter();
    letters::joined([
        name.map(|row| format!("{row:.<name_room$}")).collect(),
        letters::centred(letters::rows(left), letters::width("<")),
        letters::centred(letters::rows(value), value_room),
        letters::centred(letters::rows(right), letters::width(">")),
    ])
}

/// A text in our letters, at the left of its room as its name is. One that is too long
/// for the heavy ones is in the thin ones.
fn typed(name: &str, text: &str, is_marked: bool) -> Vec<String> {
    let (name_width, width) = TEXT_WIDTHS;
    // Whether it is marked or not, so it doesn't change with that.
    let is_long = letters::width(&format!("{text}_")) > width;
    let alphabet = if is_long {
        Alphabet::Print
    } else {
        Alphabet::Heavy
    };
    let text = end(text, is_marked, |text| alphabet.width(text) <= width);
    let both = letters::rows(name).into_iter().zip(alphabet.rows(&text));
    let row = |(name, text)| format!("{name:.<name_width$}{text:.<width$}");
    both.map(row).collect()
}

/// As much of the end of a text as `fits`, with a mark where the next letter goes while
/// it is typed.
fn end(text: &str, is_marked: bool, fits: impl Fn(&str) -> bool) -> String {
    let whole = text.to_owned() + if is_marked { "_" } else { "" };
    let ends = whole.char_indices().rev().map(|(at, _)| &whole[at..]);
    let ends = ends.take_while(|text| fits(text));
    ends.last().unwrap_or_default().into()
}

/// What stands each side of a value.
const fn arrows(is_marked: bool) -> (&'static str, &'static str) {
    if is_marked { ("<", ">") } else { (" ", " ") }
}
