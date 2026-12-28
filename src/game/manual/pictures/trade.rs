//! What the topics on trade show.

use crate::game::auction;
use crate::game::sketch::{PICTURE, Sketch, cat};
use crate::sim::{Good, Race, Rules, Suit};

impl Sketch<'_> {
    /// Each good's icon and name.
    pub fn goods(&mut self) {
        for (row, good) in Good::ALL.into_iter().enumerate() {
            let top = 12 * row;
            self.fill((0, top), (17, 11), self.art.hall.floor);
            self.icon((5, top + 3), good);
            self.print((21, top + 3), good.name(), self.art.book.ink);
        }
    }

    /// The hall with its two lines, where the store sells and buys.
    fn hall(&mut self, (sells, buys): (usize, usize)) {
        self.floor(self.art.hall.floor);
        self.fill((0, sells), (PICTURE.0, 1), self.art.hall.sells);
        self.fill((0, buys), (PICTURE.0, 1), self.art.hall.buys);
    }

    /// A buyer and a seller who meet, and a buyer still on the way.
    pub fn auction(&mut self) {
        self.hall((6, 41));
        let text = self.art.hall.text;
        self.cat((5, 24), cat(Race::default(), Suit::Red));
        self.cat((23, 13), cat(Race::Siamese, Suit::Blue));
        self.cat((40, 34), cat(Race::Calico, Suit::Green));
        self.print((15, 21), "34", text);
        self.print((33, 21), "34", text);
        self.print((48, 28), "27", text);
    }

    /// The store between its two lines.
    pub fn store(&mut self) {
        self.hall((10, 37));
        self.label((28, 3), "SELLS", self.art.hall.sells);
        self.label((28, 40), "BUYS", self.art.hall.buys);
        let (rows, palette) = auction::shelves(self.art, self.size, (Good::Rations, 7));
        self.paint.stamp(self.at((18, 13)), &rows, &palette);
    }

    /// Each good between its cheapest and its dearest.
    pub fn prices(&mut self, rules: &Rules) {
        self.floor(self.art.summary.floor);
        for (row, good) in Good::ALL.into_iter().enumerate() {
            let top = 2 + 12 * row;
            let rules = rules.market.good(good);
            self.icon((4, top + 1), good);
            let text = format!("{}-{}", rules.cheapest, rules.dearest);
            self.print((22, top + 1), &text, self.art.hall.text);
        }
    }
}
