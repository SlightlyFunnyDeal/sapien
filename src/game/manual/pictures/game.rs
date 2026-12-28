//! What the topics on your own game show.

use crate::game::art::{self, CAT_ASLEEP, CAT_WALK, CUSHION, FAN, HUMAN_SERVE, human_palette};
use crate::game::letters::{self, Alphabet};
use crate::game::sketch::{PICTURE, Sketch, cat};
use crate::game::sprite::SpriteSize;
use crate::game::{lounge, phrases};
use crate::host::Phrase;
use crate::sim::{Mood, Race, Suit};

/// An arrow up, and one down.
const UP: [&str; 3] = ["..#..", ".###.", "#####"];
const DOWN: [&str; 3] = ["#####", ".###.", "..#.."];

impl Sketch<'_> {
    /// A cap for every key.
    pub fn keys(&mut self) {
        self.floor(self.art.menu.space);
        let ink = self.art.book.ink;
        for (at, rows) in [((11, 14), UP), ((11, 25), DOWN)] {
            self.cap(at, (8, 10));
            self.mark((at.0 + 2, at.1 + 3), &rows.map(String::from), ink);
        }
        for (at, wide, text) in [
            ((2, 25), 8, "<"),
            ((20, 25), 8, ">"),
            ((2, 3), 7, "?"),
            ((11, 3), 17, "1-6"),
            ((39, 3), 15, "ESC"),
            ((31, 14), 7, "I"),
            ((39, 14), 7, "O"),
            ((47, 14), 7, "X"),
            ((31, 25), 7, "F"),
            ((39, 25), 9, "M"),
            ((8, 36), 40, "SPACE"),
        ] {
            self.cap(at, (wide, 10));
            self.label((at.0 + wide / 2, at.1 + 2), text, ink);
        }
    }

    fn cap(&mut self, at: (usize, usize), size: (usize, usize)) {
        self.fill(at, size, self.art.book.fold);
        self.fill(at, (size.0, size.1 - 1), self.art.book.paper);
    }

    /// The four traders, the highest standing first.
    pub fn winning(&mut self) {
        self.floor(self.art.summary.floor);
        let traders = [
            (cat(Race::Siamese, Suit::Red), 30),
            (cat(Race::Orange, Suit::Blue), 22),
            (cat(Race::Calico, Suit::Green), 16),
            (cat(Race::Sphynx, Suit::Purple), 10),
        ];
        for (place, (trader, tall)) in traders.into_iter().enumerate() {
            let (left, top) = (3 + 13 * place, PICTURE.1 - tall);
            self.fill((left, top), (11, tall), self.art.suit(trader.suit).colour);
            self.label(
                (left + 5, top + 3),
                &(place + 1).to_string(),
                self.art.summary.floor,
            );
            self.cat((left + 1, top - 11), trader);
        }
    }

    /// Every race as the choice has them, those of this page in colour.
    pub fn races(&mut self, shown: &[Race]) {
        self.floor(self.art.menu.space);
        for (place, race) in Race::ALL.into_iter().enumerate() {
            let suit = Suit::ALL[place % Suit::ALL.len()];
            let mut palette = self.art.cat_palette(cat(race, suit));
            if !shown.contains(&race) {
                palette = art::grey(palette);
            }
            let at = (6 + 18 * (place % 3), 2 + 16 * (place / 3));
            self.stamp(at, CAT_WALK[0], &palette);
        }
    }

    /// A cat on its cushion in the waiting room, a human with a fan, and the code.
    pub fn online(&mut self) {
        self.floor(self.art.menu.space);
        let code = letters::rows("PRRR");
        let left = (PICTURE.0 - code[0].len()) / 2;
        self.mark((left, 5), &code, self.art.menu.title);
        let red = self.art.suit(Suit::Red).colour;
        let human = human_palette(self.art, 0, None, 0);
        self.stamp((11, 21), HUMAN_SERVE, &human);
        self.stamp((21, 29), CUSHION, &lounge::cushion(self.art, red));
        let sleeper = self.art.cat_palette(cat(Race::default(), Suit::Red));
        self.stamp((23, 23), CAT_ASLEEP[0], &sleeper);
        self.stamp((20, 18), FAN[0], &art::palette(&self.art.lounge));
    }

    /// The auction hall, where a cat looks in with something to say.
    pub fn with_others(&mut self) {
        self.floor(self.art.hall.floor);
        self.fill((0, 5), (PICTURE.0, 1), self.art.hall.sells);
        self.fill((0, 44), (PICTURE.0, 1), self.art.hall.buys);
        self.cat((4, 7), cat(Race::Siamese, Suit::Blue));
        self.cat((42, 13), cat(Race::Void, Suit::Green));
        let [paper, ink] = self.art.whisper.paper(Mood::Calm);
        let text = phrases::worded(Phrase::Hurry);
        let width = Alphabet::Print.width(text) + 6;
        let left = (PICTURE.0 - width) / 2;
        self.fill((left, 26), (width, 11), paper);
        self.fill((PICTURE.0 / 2, 37), (1, 2), paper);
        self.label((PICTURE.0 / 2, 29), text, ink);
        let head: Vec<_> = phrases::head(SpriteSize::Full).collect();
        let speaker = self.art.cat_palette(cat(Race::default(), Suit::Red));
        self.stamp((25, 42), &head.join("\n"), &speaker);
    }
}
