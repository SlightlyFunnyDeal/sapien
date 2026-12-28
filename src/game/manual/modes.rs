//! What kinds of game there are: one of the manual's pages, and a line where one is
//! chosen.

use super::pages::filled;
use crate::game::sketch::Sketch;
use crate::sim::{Difficulty, Mode, Modes, Rules, WorldId};

pub(super) const PAGE: &[&str] = &[
    "A Standard game is {rounds} rounds on one world, with everything in this book.",
    "A Quick one is {quick} rounds. No Nepeta means no surveys and no soup. Two rooms are shut. Trouble comes sooner.",
    "A Campaign goes to {worlds} worlds. You choose the first. All start afresh on each, and the totals are added up.",
    "Bots are Lenient, Standard or Ruthless: how fast they are, and how hard they bargain. None cheats.",
];

/// What `mode` is like, with its numbers, where `given` are the rules without any mode's.
pub(in crate::game) fn mode(mode: Mode, given: &Rules) -> String {
    let line = match mode {
        Mode::Standard => "Standard. {rounds} rounds on one world, with everything in them.",
        Mode::Quick => {
            "Quick. {quick} rounds and no Nepeta. The humans have less time too, and know it."
        }
        Mode::Campaign => {
            "Campaign. {worlds} worlds, {rounds} rounds on each. What you come to there is added up."
        }
    };
    filled(line, &numbers(given))
}

/// Each number of the page, by its key.
pub(super) const fn numbers(rules: &Rules) -> [(&'static str, u32); 3] {
    let Modes { quick, campaign } = &rules.modes;
    [
        ("{rounds}", rules.rounds),
        ("{quick}", quick.rounds),
        ("{worlds}", campaign.worlds as u32),
    ]
}

/// How wide a round is in the picture, and how far apart two are.
const ROUND: usize = 4;
const STEP: usize = 5;

/// The worlds in the picture, whose grounds are easy to tell apart.
const WORLDS: [WorldId; 3] = [WorldId::Temperate, WorldId::Desert, WorldId::IceMoon];

impl Sketch<'_> {
    /// Each mode's name, and a row for each of its worlds with a block for each round, in
    /// the world's ground.
    pub fn modes(&mut self, given: &Rules) {
        for (mode, top) in Mode::ALL.into_iter().zip([1, 14, 27]) {
            self.print((6, top), mode.name(), self.art.book.ink);
            let rules = given.played(Difficulty::Standard, mode);
            for (row, world) in WORLDS.iter().take(rules.worlds.into()).enumerate() {
                let ground = self.art.field(*world).ground;
                for round in 0..rules.rounds as usize {
                    let at = (6 + STEP * round, top + 7 + STEP * row);
                    self.fill(at, (ROUND, ROUND), ground);
                }
            }
        }
    }
}
