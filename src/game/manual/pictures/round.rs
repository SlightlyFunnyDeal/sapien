//! What the topics on a round show.

use plurimus::ratatui_core::style::Color;

use super::{BASE, free, worked};
use crate::game::art::{
    self, BEACON, BOWL, CAT_HUNT, HUMAN_OUTSIDE, HUMAN_WALK, PUFF, TIN, WHISPER, human_palette,
};
use crate::game::sketch::{PICTURE, PLOT, Sketch, cat};
use crate::game::{colony, port, whispers};
use crate::sim::{
    Area, CORRIDOR, Good, Mood, Race, Room, Rules, SUBPIXELS, Suit, Terrain, VIEW_HEIGHT,
    VIEW_WIDTH,
};

/// How far down the picture the base's plan starts.
const PLAN_TOP: usize = 8;

impl Sketch<'_> {
    /// A tile for each part of a round.
    pub fn round(&mut self) {
        let you = cat(Race::default(), Suit::Red);
        let red = self.art.suit(Suit::Red).colour;
        let tiles = [(0, 0), (20, 0), (40, 0), (0, 24), (20, 24), (40, 24)];
        for (number, (left, top)) in (1..).zip(tiles) {
            self.label(
                (left + 8, top + 18),
                &format!("{number}"),
                self.art.book.ink,
            );
        }
        self.plot(tiles[0], free(Terrain::Fertile), None);
        self.cursor(tiles[0], 0, red);
        self.plot(tiles[1], free(Terrain::Flat), None);
        self.cat_outside((25, 5), you);
        self.flare(tiles[2]);
        self.plot(
            tiles[3],
            worked(Terrain::Fertile, Good::Rations, 4),
            Some(Suit::Red),
        );
        let (left, top) = tiles[4];
        self.fill(tiles[4], (PLOT, PLOT), self.art.hall.floor);
        self.fill((left, top + 2), (PLOT, 1), self.art.hall.sells);
        self.fill((left, top + 13), (PLOT, 1), self.art.hall.buys);
        self.cat_outside((left + 5, top + 5), you);
        let (left, top) = tiles[5];
        self.fill(tiles[5], (PLOT, PLOT), self.art.summary.floor);
        for (row, suit) in Suit::ALL.into_iter().enumerate() {
            let colour = self.art.suit(suit).colour;
            self.fill((left + 2, top + 2 + 3 * row), (12 - 2 * row, 2), colour);
        }
    }

    /// The sun over a Power plot, which glows.
    fn flare(&mut self, (left, top): (usize, usize)) {
        let light = self.art.hall.clock;
        self.fill((left, top), (PLOT, PLOT), self.art.field(self.world).ground);
        self.fill((left + 4, top + 1), (6, 4), light);
        self.fill((left + 3, top + 2), (8, 2), light);
        for ray in [2, 6, 10] {
            self.fill((left + ray, top + 6), (2, 1), light);
        }
        self.fill((left + 1, top + 9), (14, 6), light);
        self.icon((left + 5, top + 10), Good::Power);
    }

    /// The four kinds of plot, and what each is best for.
    pub fn land(&mut self, rules: &Rules) {
        let any = [Good::Rations, Good::Power, Good::Alloy];
        for (at, terrain, goods) in [
            ((0, 0), Terrain::Fertile, &any[..1]),
            ((30, 0), Terrain::Flat, &any[1..2]),
            ((0, 25), Terrain::Hills, &any[2..]),
            ((30, 25), Terrain::Mixed, &any[..]),
        ] {
            let ink = self.art.book.ink;
            self.plot(at, free(terrain), None);
            for (row, good) in goods.iter().enumerate() {
                self.icon((at.0 + 18, at.1 + 6 * row), *good);
            }
            // Three icons leave no room for a number.
            if let [good] = goods {
                let units = rules.production.output(Some(terrain), *good);
                let units = units.unwrap_or_default().to_string();
                self.print((at.0 + 20, at.1 + 9), &units, ink);
            }
            self.print((at.0, at.1 + 18), terrain.name(), ink);
        }
    }

    /// Some of the map, with three traders' boxes on it.
    pub fn land_rush(&mut self) {
        use Terrain::{Fertile, Flat, Hills, Mixed};
        let plots = [
            free(Fertile),
            free(Flat),
            free(Hills),
            free(Fertile),
            BASE,
            free(Mixed),
            free(Fertile),
            worked(Flat, Good::Power, 0),
            free(Flat),
        ];
        for (index, plot) in plots.into_iter().enumerate() {
            let at = (4 + PLOT * (index % 3), PLOT * (index / 3));
            self.plot(at, plot, plot.human.map(|_| Suit::Purple));
        }
        for (at, inside, suit) in [
            ((36, 0), 0, Suit::Red),
            ((36, 0), 1, Suit::Blue),
            ((4, 16), 0, Suit::Green),
        ] {
            self.cursor(at, inside, self.art.suit(suit).colour);
        }
    }

    /// The plot for sale, and someone walking up to a bid.
    pub fn land_sale(&mut self, rules: &Rules) {
        self.ground();
        self.plot((6, 16), free(Terrain::Hills), None);
        self.cursor((6, 16), 0, self.art.hall.clock);
        self.fill((28, 0), (28, 48), self.art.hall.floor);
        self.fill((28, 32), (28, 1), self.art.hall.buys);
        let opening = rules.market.sale.opening;
        self.print((30, 35), &opening.to_string(), self.art.hall.buys);
        self.cat((31, 14), cat(Race::default(), Suit::Blue));
        self.print((43, 12), &(opening + 50).to_string(), self.art.hall.text);
    }

    /// The way from the base to a plot, with a human behind.
    pub fn your_turn(&mut self) {
        self.ground();
        self.plot((0, 16), BASE, None);
        self.plot((36, 16), free(Terrain::Fertile), Some(Suit::Red));
        let human = human_palette(self.art, 0, Some(Good::Rations), 0);
        self.stamp((20, 19), HUMAN_OUTSIDE[0], &human);
        self.cat_outside((27, 21), cat(Race::default(), Suit::Red));
        self.fill((54, 14), (2, 34), self.art.hall.clock);
    }

    /// The base's floor plan, with a sign in each room.
    pub fn base(&mut self) {
        let floor = |ink| self.art.ink(ink);
        let (wall, corridor, writing) =
            (floor(port::WALL), floor(port::FLOOR), floor(port::WRITING));
        self.plan(port::area(0, 0, VIEW_WIDTH, VIEW_HEIGHT), wall);
        self.plan(CORRIDOR, corridor);
        for room in Room::ALL {
            let (inside, door) = (room.area(), room.floor());
            let colour = self.art.ink(port::floor_ink(room));
            let (top, bottom) = if room.is_above() {
                (inside.top, CORRIDOR.top)
            } else {
                (CORRIDOR.bottom(), inside.bottom())
            };
            self.plan(port::area(door.left, top, door.width, bottom - top), colour);
            self.plan(inside, colour);
            let middle = inside.middle();
            let across =
                |units: i32| (units / SUBPIXELS) as usize * PICTURE.0 / VIEW_WIDTH as usize;
            let (x, y) = (across(middle.x), across(middle.y) + PLAN_TOP - 2);
            match room {
                Room::Outfitter(job) => self.icon((x.saturating_sub(3), y), job),
                Room::Vet => self.cross((x, y + 3), 1),
                Room::Depot => self.label((x, y), "D", writing),
                Room::Survey => self.label((x, y), "S", writing),
                Room::Informant => self.label((x, y), "H", writing),
                Room::MilkBar => self.label((x, y), "M", writing),
            }
        }
        self.cat_outside((26, 20), cat(Race::default(), Suit::Red));
    }

    /// A part of the base, given in the rules' pixels, on the plan.
    fn plan(&mut self, area: Area, colour: Color) {
        let across = PICTURE.0 * self.size.factor();
        let scaled = |pixels: i32| pixels as usize * across / VIEW_WIDTH as usize;
        let (left, top) = (scaled(area.left), scaled(area.top));
        let size = (scaled(area.right()) - left, scaled(area.bottom()) - top);
        let corner = self.at((0, PLAN_TOP));
        self.paint
            .fill((corner.0 + left, corner.1 + top), size, colour);
    }

    /// Two plots at work, one by an improved human, and two on their way.
    pub fn humans(&mut self) {
        self.ground();
        let mut improved = worked(Terrain::Flat, Good::Power, 5);
        if let Some(human) = &mut improved.human {
            human.upgrades = 1;
        }
        self.plot(
            (6, 4),
            worked(Terrain::Fertile, Good::Rations, 4),
            Some(Suit::Red),
        );
        self.plot((34, 4), improved, Some(Suit::Red));
        self.cat((14, 30), cat(Race::default(), Suit::Red));
        for (look, left, job) in [(1, 26, Good::Alloy), (2, 37, Good::Nepeta)] {
            let palette = human_palette(self.art, look, Some(job), 0);
            self.stamp((left, 28), HUMAN_WALK[0], &palette);
        }
    }

    /// A human before The Vet and after each visit.
    pub fn vet(&mut self) {
        self.floor(self.art.ink(port::floor_ink(Room::Vet)));
        self.cross((28, 9), 2);
        for (left, upgrades) in [(5, 0), (18, 1), (31, 2), (44, 3)] {
            let palette = human_palette(self.art, 0, Some(Good::Alloy), upgrades);
            self.stamp((left, 24), HUMAN_WALK[0], &palette);
        }
    }

    /// The Vet's sign, with its middle here and its arms so many times as wide as the
    /// least one's.
    fn cross(&mut self, (x, y): (usize, usize), times: usize) {
        let red = self.art.hall.sells;
        self.fill((x - times, y - 3 * times), (2 * times, 6 * times), red);
        self.fill((x - 3 * times, y - times), (6 * times, 2 * times), red);
    }

    /// Three plots at work, each with one of these where a whisper's bubble goes.
    fn marked(&mut self, marks: [(&str, Vec<(char, Color)>); 3]) {
        self.ground();
        let jobs = [Good::Rations, Good::Power, Good::Alloy];
        for (place, ((mark, palette), job)) in marks.into_iter().zip(jobs).enumerate() {
            let left = 2 + 18 * place;
            self.plot((left, 4), worked(Terrain::Flat, job, 3), Some(Suit::Blue));
            let at = (left + whispers::PLACE.0, 4 + whispers::PLACE.1);
            self.stamp(at, mark, &palette);
        }
    }

    /// A plotter in each mood, and one who is being asked about it.
    pub fn unrest(&mut self) {
        let whispers = [Mood::Uneasy, Mood::Angry, Mood::Furious];
        self.marked(whispers.map(|mood| (WHISPER, self.art.whisper.palette(mood))));
        self.cat((31, 32), cat(Race::default(), Suit::Red));
        let human = human_palette(self.art, 1, Some(Good::Power), 0);
        self.stamp((18, 30), HUMAN_WALK[0], &human);
        self.stamp((24, 25), WHISPER, &self.art.whisper.palette(Mood::Uneasy));
    }

    /// Two plots whose humans had soup beside one whose human whispers, and what is in it.
    pub fn soup(&mut self) {
        let bowl = colony::palette(self.art, self.world);
        let whisper = self.art.whisper.palette(Mood::Uneasy);
        self.marked([
            (BOWL, bowl.clone()),
            (BOWL, bowl.clone()),
            (WHISPER, whisper),
        ]);
        self.icon((9, 36), Good::Nepeta);
        self.print((20, 37), ">", self.art.menu.prompt);
        self.stamp((28, 36), BOWL, &bowl);
        let human = human_palette(self.art, 1, Some(Good::Power), 0);
        self.stamp((38, 30), HUMAN_WALK[0], &human);
    }

    /// A hunter after humans who run from the base to the edges, and what became of two
    /// more.
    pub fn restructuring(&mut self) {
        self.ground();
        self.plot((20, 6), BASE, None);
        let hunter = self.art.cat_palette(cat(Race::default(), Suit::Red));
        self.stamp((19, 28), CAT_HUNT[0], &hunter);
        for (look, at, job) in [
            (0, (50, 14), Good::Rations),
            (1, (9, 26), Good::Power),
            (2, (1, 36), Good::Alloy),
        ] {
            let palette = human_palette(self.art, look, Some(job), 0);
            self.stamp(at, HUMAN_OUTSIDE[1], &palette);
        }
        let left = art::palette(&self.art.hunt);
        self.stamp((40, 30), TIN, &left);
        self.stamp((42, 38), PUFF, &left);
    }

    /// A flare over Power plots, and a cat on its way to a beacon.
    pub fn events(&mut self) {
        self.ground();
        let flare = self.art.hall.clock;
        for (at, size) in [((11, 0), (6, 6)), ((9, 1), (10, 4)), ((13, 8), (2, 3))] {
            self.fill(at, size, flare);
        }
        for left in [5, 21] {
            self.fill((left, 8), (2, 2), flare);
        }
        for left in [0, 16] {
            let plot = worked(Terrain::Flat, Good::Power, 6);
            self.plot((left, 13), plot, Some(Suit::Blue));
        }
        self.plot((38, 30), free(Terrain::Mixed), None);
        self.stamp((47, 34), BEACON, &self.art.beacon.palette(true));
        self.cat_outside((26, 36), cat(Race::default(), Suit::Red));
    }

    /// Three plots on one job, and one on another.
    pub fn production(&mut self) {
        self.ground();
        for (left, terrain, made) in [
            (4, Terrain::Fertile, 5),
            (20, Terrain::Fertile, 6),
            (36, Terrain::Flat, 2),
        ] {
            self.plot(
                (left, 6),
                worked(terrain, Good::Rations, made),
                Some(Suit::Red),
            );
        }
        self.plot(
            (20, 27),
            worked(Terrain::Flat, Good::Power, 4),
            Some(Suit::Blue),
        );
    }
}
