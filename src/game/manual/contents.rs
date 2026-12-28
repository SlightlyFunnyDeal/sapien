//! What the book is open at, and its contents: every topic by its group, on the two
//! pages after the cover.

use plurimus::ratatui_core::style::{Color, Modifier, Style};
use plurimus::ratatui_core::text::{Line, Span};

use super::pages::Topic;
use super::{Leaf, Pages};
use crate::game::art::Art;
use crate::game::letters::{Alphabet, HEIGHT};
use crate::game::menu::{Menu, moved};
use crate::game::paint::Paint;
use crate::game::play::Play;
use crate::game::settings;

/// The number of the left one of its two pages.
pub(super) const NUMBER: usize = 2;

/// Each group's name, by the topic it begins with.
const GROUPS: [(Topic, &str); 3] = [
    (Topic::Keys, "Your game"),
    (Topic::Round, "A round"),
    (Topic::Goods, "Trade"),
];
/// The first topic on the right page.
const RIGHT: Topic = GROUPS[1].0;

/// Between two rows of print, and what a new group adds.
const LEADING: usize = 1;
const GAP: usize = 3;
/// How far a topic is set in under its group, in pixels of print and in characters.
const INDENT: usize = 4;
const TYPED_INDENT: usize = 2;

/// What the book is open at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::game) enum Page {
    Cover,
    /// The contents, and which topic is marked there.
    Contents(Topic),
    About(Topic),
}

impl Page {
    /// The page someone who asks now most likely wants.
    pub fn now(play: &Play, menu: Menu) -> Self {
        Topic::now(play, menu).map_or(Self::Cover, Self::About)
    }

    /// The page `by` further on, or the last one that way. The contents mark the topic
    /// one comes from.
    pub fn turned(self, by: i32) -> Self {
        let (at, from) = match self {
            Self::Cover => (0, Topic::ALL[0]),
            Self::Contents(topic) => (1, topic),
            Self::About(topic) => (2 + topic as usize, topic),
        };
        match moved(at, by, 2 + Topic::ALL.len()) {
            0 => Self::Cover,
            1 => Self::Contents(from),
            at => Self::About(Topic::ALL[at - 2]),
        }
    }

    /// The same page, but the contents with the mark `by` further down, round and round.
    pub fn marked(self, by: i32) -> Self {
        match self {
            Self::Contents(topic) => {
                let at = settings::turned(topic as usize, by, Topic::ALL.len());
                Self::Contents(Topic::ALL[at])
            }
            page => page,
        }
    }

    /// From the contents the topic that is marked, and from any other page the contents.
    pub fn chosen(self) -> Self {
        match self {
            Self::Cover => self.turned(1),
            Self::Contents(topic) => Self::About(topic),
            Self::About(topic) => Self::Contents(topic),
        }
    }
}

/// A line of the contents: a group's name, or a topic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Entry {
    Group(&'static str),
    About(Topic),
}

/// What is on a page.
fn entries(leaf: Leaf) -> impl Iterator<Item = Entry> {
    let is_here = move |topic: &Topic| (*topic as usize >= RIGHT as usize) == (leaf == Leaf::Right);
    Topic::ALL.into_iter().filter(is_here).flat_map(|topic| {
        let group = GROUPS.iter().find(|(first, _)| *first == topic);
        let name = group.map(|(_, name)| Entry::Group(name));
        name.into_iter().chain([Entry::About(topic)])
    })
}

/// Prints both pages, with a bar behind the topic that is marked, and returns how far
/// down the longer one ends.
pub(super) fn print(paint: &mut Paint, pages: &Pages, marked: Topic, art: &Art) -> usize {
    let ends = Leaf::ALL.map(|leaf| {
        let (left, mut top) = (pages.left(leaf), pages.margin);
        for entry in entries(leaf) {
            if matches!(entry, Entry::Group(_)) && top > pages.margin {
                top += GAP;
            }
            if entry == Entry::About(marked) {
                let size = (pages.width() + 4, HEIGHT + 2);
                paint.fill((left - 2, top - 1), size, art.book.edge.into());
            }
            print_entry(paint, (left, top), pages.width(), entry, art);
            top += HEIGHT + LEADING;
        }
        top - LEADING
    });
    ends[0].max(ends[1])
}

fn print_entry(
    paint: &mut Paint,
    (left, top): (usize, usize),
    width: usize,
    entry: Entry,
    art: &Art,
) {
    let mut write = |at: usize, text: &str, ink: Color| {
        paint.write((at, top), Alphabet::Print, text, ink);
    };
    match entry {
        Entry::Group(name) => write(left, name, art.book.heading.into()),
        Entry::About(topic) => {
            let number = topic.number().to_string();
            write(left + INDENT, topic.heading(), art.book.ink.into());
            let end = left + width - Alphabet::Print.width(&number);
            write(end, &number, art.book.faint.into());
        }
    }
}

/// The same for one page in the terminal's own text, `width` characters wide.
pub(super) fn typed(leaf: Leaf, marked: Topic, width: usize, art: &Art) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    for entry in entries(leaf) {
        if matches!(entry, Entry::Group(_)) && !lines.is_empty() {
            lines.push(Line::default());
        }
        let line = typed_entry(entry, width, art);
        lines.push(if entry == Entry::About(marked) {
            line.style(Style::new().bg(art.book.edge.into()))
        } else {
            line
        });
    }
    lines
}

fn typed_entry(entry: Entry, width: usize, art: &Art) -> Line<'static> {
    let ink = |colour: Color| Style::new().fg(colour);
    match entry {
        Entry::Group(name) => {
            let style = ink(art.book.heading.into()).add_modifier(Modifier::BOLD);
            Line::styled(name.to_uppercase(), style)
        }
        Entry::About(topic) => {
            // A space at the end keeps the number off the end of the bar.
            let number = format!("{} ", topic.number());
            let name = format!("{:TYPED_INDENT$}{}", "", topic.heading());
            let rest = width.saturating_sub(number.len());
            Line::from(vec![
                Span::styled(format!("{name:<rest$}"), ink(art.book.ink.into())),
                Span::styled(number, ink(art.book.faint.into())),
            ])
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_lists_every_topic_once_and_in_order() {
        let listed: Vec<_> = Leaf::ALL.into_iter().flat_map(entries).collect();
        let topics = listed.iter().filter_map(|entry| match entry {
            Entry::About(topic) => Some(*topic),
            Entry::Group(_) => None,
        });
        assert!(topics.eq(Topic::ALL));
        assert_eq!(listed.len(), Topic::ALL.len() + GROUPS.len());
        for leaf in Leaf::ALL {
            assert!(matches!(entries(leaf).next(), Some(Entry::Group(_))));
        }
        for (at, topic) in Topic::ALL.into_iter().enumerate() {
            assert_eq!(topic as usize, at, "{topic:?}");
            assert_eq!(topic.number(), 4 + 2 * at, "after the contents on 2 and 3");
        }
    }
}
