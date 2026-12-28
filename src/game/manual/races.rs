//! Who each race is and what it is good at: two of the manual's pages, and a line
//! where one is chosen.

use super::pages::filled;
use crate::sim::{Good, Race, Rules};

/// Each race's line, in the rules' order.
const RACES: [&str; 9] = [
    "Orange. They share one mind. 1 round in {one_in} it is yours: a longer turn, and you see Unrest.",
    "Siamese. They never stop talking. The store pays {better}% more and charges {better}% less.",
    "Maine Coon. Frontier miners. Alloy and Nepeta plots make {mined} more.",
    "Void. Stealth navigators. Bad luck can't find them.",
    "Tuxedo. Bankers. {interest}% interest each round, up to {most}.",
    "Calico. Gene-engineers. Outfits cost {dressed}, and a human's next one costs nothing.",
    "Sphynx. Ancient sun priests. Power plots make {sunny} more.",
    "Persian. Fading aristocracy. {richer} more credits, and walks {slower}% slower.",
    "Stray. No house, no charter, and {poorer} fewer credits.",
];

/// How many of them are on the first two pages.
pub(super) const FIRST: usize = 5;

/// Those on the first pages, and those on the next.
pub(super) const PAGES: (&[&str], &[&str]) = RACES.split_at(FIRST);

/// Who a race is and what it is good at, with the numbers of `rules`.
pub(in crate::game) fn race(race: Race, rules: &Rules) -> String {
    filled(RACES[race as usize], &numbers(rules))
}

/// Each number the lines name, by its key.
pub(super) fn numbers(rules: &Rules) -> [(&'static str, u32); 10] {
    let edge = |race| rules.edge(race);
    let grows = |race, good: Good| edge(race).grows[good as usize].into();
    let interest = edge(Race::Tuxedo).interest;
    [
        (
            "{one_in}",
            edge(Race::Orange).mind.map_or(0, |mind| mind.one_in.into()),
        ),
        ("{better}", edge(Race::Siamese).store.into()),
        ("{mined}", grows(Race::MaineCoon, Good::Alloy)),
        ("{interest}", interest.map_or(0, |it| it.percent.into())),
        ("{most}", interest.map_or(0, |it| it.most.into())),
        (
            "{dressed}",
            edge(Race::Calico).outfits.map_or(0, |it| it.first.into()),
        ),
        ("{sunny}", grows(Race::Sphynx, Good::Power)),
        ("{richer}", edge(Race::Persian).purse.unsigned_abs().into()),
        (
            "{slower}",
            100_u16.saturating_sub(edge(Race::Persian).walk).into(),
        ),
        ("{poorer}", edge(Race::Stray).purse.unsigned_abs().into()),
    ]
}
