//! The intro's pictures, each after as many of its steps as have happened.

use super::props::Machine;
use super::stage::{Pen, Stage};
use super::story::{FLIGHT, Shot};
use crate::game::art::{
    self, BOX, CAT_ASLEEP, CAT_POUNCE, CAT_WALK, CITY, CLERK, CROW, DOG, EARTH, HUMAN_WALK,
    JOB_ICONS, MOUSE, PAW, PLANT, SHIP, SLUMPED, human_palette,
};
use crate::game::cue::{Effect, Tune};
use crate::game::letters::{self, Alphabet};
use crate::game::panel::BODY;
use crate::game::sketch::cat;
use crate::game::sprite;
use crate::game::title::{NAME, stars};
use crate::game::walkers::CAT;
use crate::sim::{Cat, Good, Race, Suit};

/// The rows where the office's floor starts and where people stand on it.
const FLOOR: usize = 59;
const FEET: usize = 67;
const CLERK_TALL: usize = 15;
/// Where whoever has a question stands, the first in line at the right.
const LINE: [usize; 7] = [91, 77, 63, 49, 35, 21, 7];
/// How tall the machine is.
const MACHINE_TALL: usize = 44;

/// What the line asks, and what it says once it feels fine: the place each tail points at.
pub(super) const ASKED: [((usize, usize), &str); 5] = [
    ((94, 50), "WHY?"),
    ((52, 42), "ARE YOU SURE?"),
    ((10, 50), "IS THIS A RASH?"),
    ((24, 32), "WHAT IS FOR DINNER?"),
    ((66, 24), "MAKE IT FUNNIER"),
];
pub(super) const SAID: [((usize, usize), &str); 4] = [
    ((94, 50), "OK."),
    ((66, 50), "NICE CAT."),
    ((40, 42), "CAN I CARRY IT?"),
    ((10, 50), "FINE."),
];

/// What is on the machine's list, how it did, and whether that will do.
pub(super) const SHORTLIST: [(&str, &str, bool); 3] = [
    ("DOG", "Wants to help.", false),
    ("CROW", "Wants to know why.", false),
    ("CAT", "Did not look up.", true),
];

/// What is known of the parasite.
pub(super) const KNOWN: [&str; 5] = [
    "Lives in: cats",
    "Harm to cats: none",
    "Mice who have it: like cats",
    "Humans who have it: 1 in 3",
    "They have not noticed",
];

/// What a human is on paper, a line at a time.
const ON_PAPER: [&str; 5] = [
    "Semi-autonomous",
    "primate for",
    "industry,",
    "extraction and",
    "Nepeta",
];

/// Who comes out of the box, one after another.
pub(super) const OUT: [Cat; 3] = [
    cat(Race::Persian, Suit::Purple),
    cat(Race::Void, Suit::Green),
    cat(Race::MaineCoon, Suit::Blue),
];

/// Who leaves with seeds, one after another. The Orange doesn't.
pub(super) const PACKED: [Cat; 4] = [OUT[0], OUT[1], OUT[2], cat(Race::Tuxedo, Suit::Red)];

impl Shot {
    /// What hums meanwhile: the machine, and in the end the ship.
    pub const fn tune(self) -> Tune {
        match self {
            Self::Leave => Tune::Engine,
            _ => Tune::Machine,
        }
    }

    /// What one of its steps sounds like: a stamp comes down on every second one of the
    /// shortlist and on the paper, and whoever leaves the box speaks up.
    pub fn effect(self, step: usize) -> Option<Effect> {
        match self {
            _ if step == 0 => None,
            Self::Shortlist => step.is_multiple_of(2).then_some(Effect::Stamp),
            Self::Improved => OUT.get(step - 1).map(|cat| Effect::Call(cat.race)),
            Self::OnPaper => Some(Effect::Stamp),
            _ => None,
        }
    }
}

impl Stage<'_> {
    /// Draws a picture after so many of its steps.
    pub fn draw(&mut self, shot: Shot, step: usize) {
        match shot {
            Shot::Asked => self.asked(step),
            Shot::AskedAgain => self.asked_again(step),
            Shot::Shortlist => self.shortlist(step),
            Shot::Parasite => self.parasite(step),
            Shot::Plant => self.plant(step),
            Shot::Calm => self.calm(step),
            Shot::Improved => self.improved(step),
            Shot::OnPaper => self.on_paper(step),
            Shot::Packed => self.packed(step),
            Shot::Leave => self.leave(step),
        }
    }

    /// A pen for the machine's own screen.
    fn glow(&self, alphabet: Alphabet) -> Pen {
        let story = &self.sketch.art.story;
        Pen::new(alphabet, story.glow, story.screen)
    }

    /// The machine with its foot on a row, and what is on its screen.
    fn machine(&mut self, (left, foot): (usize, usize), doing: Machine, says: &[&str]) {
        let top = foot - MACHINE_TALL;
        self.sketch.machine((left, top), doing);
        let first = (top + 6) & !1;
        let pen = self.glow(Alphabet::Print);
        for (row, text) in says.iter().enumerate() {
            self.say_amid((left + 14, first + 4 * row), text, pen);
        }
    }

    /// Someone who works here, the `index`th in line.
    fn clerk(&mut self, index: usize, is_calm: bool) {
        let story = &self.sketch.art.story;
        let look = &self.sketch.art.human.looks[index % self.sketch.art.human.looks.len()];
        let mut palette = art::palette(&story.clerk);
        palette.extend([
            ('h', look.hair.into()),
            ('s', look.skin.into()),
            ('w', story.shirts[index % story.shirts.len()].into()),
            ('t', story.ties[index % story.ties.len()].into()),
        ]);
        let sprite = if is_calm { SLUMPED } else { CLERK };
        let at = (LINE[index], FEET - CLERK_TALL);
        self.sketch.stamp(at, sprite, &palette);
    }

    fn cat(&mut self, at: (usize, usize), sprite: &str, cat: Cat) {
        let palette = self.sketch.art.cat_palette(cat);
        self.sketch.stamp(at, sprite, &palette);
    }

    /// A cat upright, walking right with one foot before the other.
    fn walking(&mut self, left: usize, foot: usize, cat: Cat) {
        let rows = sprite::mirrored(&self.sketch.size.rows(CAT_WALK[foot]));
        let palette = self.sketch.art.cat_palette(cat);
        let at = self.sketch.at((left, FEET - CAT.1));
        self.sketch.paint.stamp(at, &rows, &palette);
    }

    /// A cat asleep on a floor.
    fn asleep(&mut self, (left, top): (usize, usize), cat: Cat) {
        let mut rows = self.sketch.size.rows(CAT_ASLEEP[0]);
        rows.truncate(BODY * self.sketch.size.factor());
        let palette = self.sketch.art.cat_palette(cat);
        let at = self.sketch.at((left, top - BODY));
        self.sketch.paint.stamp(at, &rows, &palette);
    }

    /// A cat asleep on top of the machine with its foot on a row, and its tail in front.
    fn warm(&mut self, (left, foot): (usize, usize), cat: Cat) {
        self.cat((left, foot - MACHINE_TALL - BODY), CAT_ASLEEP[0], cat);
    }

    fn office(&mut self) {
        self.room(&self.sketch.art.story.office, FLOOR);
    }

    fn asked(&mut self, step: usize) {
        self.office();
        self.sketch.prop((10, 8), CITY);
        self.machine((106, FEET), Machine::Ready, &["READY", "", "_"]);
        self.clerk(3, false);
        self.clerk(2, false);
        if step > 0 {
            self.bubble((52, 50), "CAN YOU DO EVERYTHING FOR US?");
        }
    }

    fn asked_again(&mut self, step: usize) {
        self.office();
        let doing = if step < ASKED.len() {
            Machine::Ready
        } else {
            Machine::Busy
        };
        self.machine((106, FEET), doing, &["YES"; 3][..step.div_ceil(2)]);
        for index in 0..LINE.len() {
            self.clerk(index, false);
        }
        for (over, question) in &ASKED[..step] {
            self.bubble(*over, question);
        }
    }

    fn shortlist(&mut self, step: usize) {
        self.flood(self.sketch.art.story.screen.into());
        let pen = self.glow(Alphabet::Heavy);
        self.say_amid((72, 2), "SHORTLIST: WHO WOULD LEAVE ME ALONE?", pen);
        for (index, card) in SHORTLIST.iter().enumerate().take(step.div_ceil(2)) {
            self.card(index, card, step / 2 > index);
        }
    }

    /// Someone on the list: a photograph, a note, and in the end a stamp.
    fn card(&mut self, index: usize, card: &(&str, &str, bool), is_settled: bool) {
        let &(name, note, will_do) = card;
        let (story, book) = (&self.sketch.art.story, &self.sketch.art.book);
        let left = 5 + 46 * index;
        self.sketch.fill((left, 9), (42, 56), book.paper);
        self.sketch.fill((left, 9), (42, 1), book.edge);
        self.sketch.fill((left + 4, 14), (34, 24), story.backdrop);
        match index {
            0 => self.sketch.prop((left + 14, 27), DOG),
            1 => self.sketch.prop((left + 16, 27), CROW),
            _ => self.asleep((left + 11, 38), Cat::default()),
        }
        let pen = |alphabet| Pen::new(alphabet, book.ink, book.paper);
        self.say_amid((left + 21, 42), name, pen(Alphabet::Heavy));
        self.say_amid((left + 21, 48), note, pen(Alphabet::Print));
        let (text, ink) = if will_do {
            ("APPROVED", story.approved)
        } else {
            ("REJECTED", book.heading)
        };
        if is_settled {
            self.stamped((left + 21, 56), text, ink.into(), book.paper.into());
        }
    }

    fn parasite(&mut self, step: usize) {
        let story = &self.sketch.art.story;
        self.flood(story.screen.into());
        self.sketch.slide((38, 40), step);
        let heading = letters::rows("T. GONDII");
        self.sketch.mark((80, 11), &heading, story.glow);
        let pen = self.glow(Alphabet::Print);
        for (row, known) in KNOWN.iter().enumerate().take(step.div_ceil(2)) {
            self.say((80, 22 + 6 * row), known, pen);
        }
        self.sketch
            .fill((78, FEET), (60, 1), self.sketch.art.human.joint);
        self.sketch.prop((80, FEET - 6), MOUSE);
        self.asleep((93, FEET), cat(Race::Siamese, Suit::Red));
    }

    /// The plant grows, and then somebody has a smell of it.
    fn plant(&mut self, step: usize) {
        self.office();
        self.machine((106, FEET), Machine::Ready, &["NEW", "PLANT", "_"]);
        let grown = step.min(PLANT.len() - 1);
        let tall = PLANT[grown].lines().count() / 2;
        self.sketch.prop((82, FEET + 1 - tall), PLANT[grown]);
        for index in 2..5 {
            self.clerk(index, index == 2 && step >= PLANT.len());
        }
        if step > PLANT.len() {
            self.bubble((64, 50), "SMELLS NICE.");
        }
    }

    /// A shelf of it on the wall.
    fn shelf(&mut self) {
        let story = &self.sketch.art.story;
        let (leaf, pot, wood) = (story.prop('l'), story.prop('a'), story.prop('j'));
        for left in (15..80).step_by(13) {
            let ink = [('j', leaf.into())];
            self.sketch
                .stamp((left, 6), JOB_ICONS[Good::Nepeta as usize], &ink);
            self.sketch.fill((left, 13), (7, 5), pot);
        }
        self.sketch.fill((12, 18), (65, 2), wood);
    }

    fn calm(&mut self, step: usize) {
        self.office();
        self.shelf();
        self.machine((106, FEET), Machine::Content, &["", "", "_"]);
        self.warm((109, FEET), cat(Race::Persian, Suit::Red));
        for index in 0..LINE.len() {
            self.clerk(index, index % 3 == 1);
        }
        for (over, remark) in &SAID[..step] {
            self.bubble(*over, remark);
        }
    }

    fn improved(&mut self, step: usize) {
        self.office();
        self.machine((2, FEET), Machine::Ready, &["BOX", "PUT", "OUT"]);
        // Whoever goes in has nothing on yet.
        for (left, race) in [(37, Race::Tuxedo), (52, Race::Calico)] {
            self.cat((left, FEET - 7), CAT_POUNCE[0], cat(race, Suit::Red));
        }
        self.sketch.cat((79, 40), Cat::default());
        self.sketch.prop((62, FEET - 22), BOX);
        let story = &self.sketch.art.story;
        let pen = Pen::new(Alphabet::Print, story.prop('j'), story.prop('x'));
        self.say_amid((81, 58), "This side up", pen);
        for (place, cat) in OUT[..step].iter().rev().enumerate() {
            self.walking(103 + 14 * place, place % 2, *cat);
        }
    }

    fn on_paper(&mut self, step: usize) {
        let (art, book) = (self.sketch.art, &self.sketch.art.book);
        self.flood(art.story.office.edge.into());
        self.sketch.fill((12, 6), (120, 68), book.paper);
        self.sketch.fill((12, 6), (120, 1), book.edge);
        self.sketch.fill((131, 6), (1, 68), book.edge);
        self.sketch.fill((18, 13), (32, 42), art.human.steel);
        let human = letters::enlarged(&self.sketch.size.rows(HUMAN_WALK[0]), 3);
        let palette = human_palette(art, 3, Some(Good::Rations), 0);
        let at = self.sketch.at((23, 16));
        self.sketch.paint.stamp(at, &human, &palette);
        self.sketch
            .mark((56, 13), &letters::rows(NAME), book.heading);
        let pen = |alphabet, ink| Pen::new(alphabet, ink, book.paper);
        for (row, line) in ON_PAPER.iter().enumerate() {
            let pen = pen(Alphabet::Heavy, book.ink);
            self.say((56, 22 + 4 * row), line, pen);
        }
        let faint = pen(Alphabet::Print, book.faint);
        self.say((56, 46), "Carries: T. gondii, version 2", faint);
        self.say((56, 50), "Questions: none. Calm until: see back", faint);
        self.sketch.fill((18, 59), (108, 1), book.edge);
        self.say((18, 64), "Signed for by", faint);
        self.say((74, 64), "Item 1 of 8,112,000,000", faint);
        if step > 0 {
            let paw = letters::enlarged(&self.sketch.size.rows(PAW), 2);
            let at = self.sketch.at((50, 61));
            let ink = [('a', book.ink.into())];
            self.sketch.paint.stamp(at, &paw, &ink);
        }
    }

    fn packed(&mut self, step: usize) {
        self.office();
        self.machine((8, FEET), Machine::Ready, &["NEPETA", "LIKES", "SPACE"]);
        self.warm((11, FEET), Cat::default());
        let art = self.sketch.art;
        for (at, colour) in [((35, 10), art.menu.prompt), ((40, 4), art.menu.dim)] {
            let at = self.sketch.at(at);
            let ink = colour.into();
            self.sketch.paint.write(at, Alphabet::Heavy, "Z", ink);
        }
        for (place, cat) in PACKED[..step].iter().enumerate() {
            let left = 122 - 20 * place;
            self.walking(left, place % 2, *cat);
            self.seeds(left - 6);
        }
    }

    /// A crate of Nepeta's seeds on the floor.
    fn seeds(&mut self, left: usize) {
        let art = self.sketch.art;
        let (wood, strap) = (art.story.prop('j'), art.story.prop('x'));
        self.sketch.fill((left, FEET - 6), (6, 6), wood);
        self.sketch.fill((left + 1, FEET - 8), (4, 1), wood);
        self.sketch.fill((left + 1, FEET - 7), (4, 1), strap);
        let label = art.jobs[Good::Nepeta as usize].colour;
        self.sketch.fill((left + 2, FEET - 4), (2, 2), label);
    }

    fn leave(&mut self, step: usize) {
        let art = self.sketch.art;
        let paint = &mut *self.sketch.paint;
        for at in stars(self.view) {
            paint.fill(at, (1, 1), art.menu.stars.into());
        }
        let earth = self.sketch.size.rows(EARTH);
        let palette = art::palette(&art.story.props);
        let foot = self.view.1 - earth.len();
        paint.stamp((0, foot), &earth, &palette);
        // From behind the Earth to beyond the edge of the window.
        let (from, top) = self.sketch.at((44, 34 - step / 2));
        let left = from + (self.view.0 - from) * step / FLIGHT;
        let ship = sprite::mirrored(&self.sketch.size.rows(SHIP));
        self.sketch
            .paint
            .stamp((left, top), &ship, &art::palette(&art.ship));
    }
}
