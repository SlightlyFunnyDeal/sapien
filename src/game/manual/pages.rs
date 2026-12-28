//! What the manual says. It describes the game as it is, so a change to how
//! the game plays changes a page here too. Its numbers come from the rules.

use super::{contents, modes, races, worlds};
use crate::game::lounge::Line;
use crate::game::menu::Menu;
use crate::game::play::{Play, SEAT};
use crate::sim::{Good, Lot, Phase, Place, Rules, TICKS_PER_SECOND, Terrain};

/// What two facing pages are about, in the order they are bound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::game) enum Topic {
    Keys,
    Winning,
    Modes,
    Races,
    MoreRaces,
    Worlds,
    DesertPenal,
    JungleLava,
    IceAsteroid,
    Online,
    WithOthers,
    Round,
    Land,
    LandRush,
    LandSale,
    YourTurn,
    Base,
    Humans,
    Vet,
    Unrest,
    Soup,
    Restructuring,
    Events,
    Production,
    Goods,
    Auction,
    Store,
    Prices,
}

impl Topic {
    pub const ALL: [Self; 28] = [
        Self::Keys,
        Self::Winning,
        Self::Modes,
        Self::Races,
        Self::MoreRaces,
        Self::Worlds,
        Self::DesertPenal,
        Self::JungleLava,
        Self::IceAsteroid,
        Self::Online,
        Self::WithOthers,
        Self::Round,
        Self::Land,
        Self::LandRush,
        Self::LandSale,
        Self::YourTurn,
        Self::Base,
        Self::Humans,
        Self::Vet,
        Self::Unrest,
        Self::Soup,
        Self::Restructuring,
        Self::Events,
        Self::Production,
        Self::Goods,
        Self::Auction,
        Self::Store,
        Self::Prices,
    ];

    /// The number of the left one of its two pages. Those before the first are the contents'.
    pub const fn number(self) -> usize {
        contents::NUMBER + 2 + 2 * self as usize
    }

    /// The topic someone who asks now most likely wants, if they don't want the whole book.
    pub(super) fn now(play: &Play, menu: Menu) -> Option<Self> {
        match menu {
            Menu::Playing => {}
            Menu::Race(cat) | Menu::Lounge(Line::Race, cat)
                if (cat.race as usize) < races::FIRST =>
            {
                return Some(Self::Races);
            }
            Menu::Race(_) | Menu::Lounge(Line::Race, _) => return Some(Self::MoreRaces),
            Menu::Lounge(..) => return Some(Self::Online),
            Menu::Intro | Menu::Title(_) | Menu::Suit(_) => return None,
        }
        Some(match &play.view().phase {
            Phase::Arrival(_) | Phase::Departure(_) => Self::Round,
            Phase::Standings { .. } | Phase::Over => Self::Winning,
            Phase::LandRush(_) => Self::LandRush,
            Phase::Turn(turn) if turn.seat != SEAT => Self::YourTurn,
            Phase::Turn(turn) => match turn.place {
                Place::Port(_) => Self::Base,
                Place::Map(_) => Self::Humans,
            },
            Phase::Uprising(_) => Self::Restructuring,
            Phase::Happening { .. } => Self::Events,
            Phase::Production(_) => Self::Production,
            Phase::Auction(market) => match market.lot {
                Lot::Plot(_) => Self::LandSale,
                Lot::Good(_) => Self::Auction,
            },
        })
    }

    pub const fn heading(self) -> &'static str {
        self.page().0
    }

    /// Its paragraphs, with numbers from the rules as they are played, but from those
    /// `given`, without any mode's, where it tells of all modes.
    pub fn text(self, (rules, given): (&Rules, &Rules)) -> Vec<String> {
        let numbers = all_numbers(if self == Self::Modes { given } else { rules });
        self.page()
            .1
            .iter()
            .map(|text| filled(text, &numbers))
            .collect()
    }

    /// Its heading and its paragraphs, with a key for each number.
    const fn page(self) -> (&'static str, &'static [&'static str]) {
        match self {
            Self::Keys => ("Keys", KEYS),
            Self::Winning => ("How to win", WINNING),
            Self::Modes => ("Kinds of game", modes::PAGE),
            Self::Races => ("The races", races::PAGES.0),
            Self::MoreRaces => ("More races", races::PAGES.1),
            Self::Worlds => ("The worlds", worlds::PAGES[0]),
            Self::DesertPenal => ("Desert, Penal", worlds::PAGES[1]),
            Self::JungleLava => ("Jungle, Lava", worlds::PAGES[2]),
            Self::IceAsteroid => ("Ice, Asteroid", worlds::PAGES[3]),
            Self::Online => ("Playing online", ONLINE),
            Self::WithOthers => ("With others", WITH_OTHERS),
            Self::Round => ("A round", ROUND),
            Self::Land => ("The land", LAND),
            Self::LandRush => ("Land rush", LAND_RUSH),
            Self::LandSale => ("Land sale", LAND_SALE),
            Self::YourTurn => ("Your turn", YOUR_TURN),
            Self::Base => ("The base", BASE),
            Self::Humans => ("The humans", HUMANS),
            Self::Vet => ("The Vet", VET),
            Self::Unrest => ("Unrest", UNREST),
            Self::Soup => ("Soup", SOUP),
            Self::Restructuring => ("Restructuring", RESTRUCTURING),
            Self::Events => ("Events", EVENTS),
            Self::Production => ("Production", PRODUCTION),
            Self::Goods => ("Goods", GOODS),
            Self::Auction => ("The auction", AUCTION),
            Self::Store => ("The store", STORE),
            Self::Prices => ("Prices", PRICES),
        }
    }
}

const KEYS: &[&str] = &[
    "Arrows or WASD, held, walk. In a menu they choose. While you wait, they look round.",
    "Space acts: it claims, buys, places and goes on. In a menu Enter does too.",
    "On a plot, I checks a human for trouble, O makes yours work late, and X stirs up a rival's.",
    "F speeds up bots. M turns off the music, then all sound. With others, 1 to 6 talk.",
    "? opens this book. Esc pauses, or goes back.",
];

const WINNING: &[&str] = &[
    "Four traders share one colony. Each claims land, puts humans to work on it and sells what they make.",
    "After {rounds} rounds the highest standing wins: your credits, your goods at the market price, {plot} for each plot and {human} for each human at work, more if improved.",
    "At the end the four standings together say if the colony is ruined or rich.",
    "A game you leave waits on the title.",
];

const ONLINE: &[&str] = &[
    "Up to four people can share a colony, on a server that somebody runs. It notes your key and address for two weeks. A terminal with ssh has Online on the title.",
    "Create makes a game, and whoever has its code can join. The first one there sets it up and begins it. Bots take the empty chairs. Play strangers finds you some.",
    "If you leave, a bot minds your chair. Two people on one machine need a --data <folder> each.",
];

const WITH_OTHERS: &[&str] = &[
    "1 to 6 say: Meow. Adequate. Any day now. Meet me halfway. That was mine. Litter box. Back soon. The pause box silences the others.",
    "Events and summaries stay until all have pressed Space, or for {read} seconds. On the summary a paw says who has.",
    "Let two turns go by, and a bot has your chair until you press a key.",
    "A bell calls you back from another window. At the end, Space leads to another game.",
];

const ROUND: &[&str] = &[
    "1. Land rush: everyone claims a plot.",
    "2. Turns: one trader at a time, the lowest standing first.",
    "3. Event: one thing happens to the whole colony.",
    "4. Production: all eat, then the plots make goods.",
    "5. Auctions: Rations, Power, Alloy, then Nepeta.",
    "6. The summary: who owns what. When a paw blinks in the corner, press Space.",
];

const LAND: &[&str] = &[
    "Fertile land makes {fertile} Rations. It has a river, an oasis, a hot spring or a vent.",
    "Flat land makes {flat} Power. It is bare.",
    "Hills make {hills} Alloy. They have two or three mounds.",
    "Mixed land makes {mixed} of any. It has one mound.",
    "Any other job makes {poor}. Some worlds add to these numbers.",
    "Each plot also hides how much Nepeta it can make, 0 to 4. A survey tells you.",
];

const LAND_RUSH: &[&str] = &[
    "You have {rush} seconds. Move your box to a free plot and claim it. One plot each, free of charge.",
    "If two claim the same plot at nearly the same time, the lower standing gets it. The other may try again while time is left.",
    "The base is not for claiming. It has been tried.",
];

const LAND_SALE: &[&str] = &[
    "Some rounds one more plot is sold, to whoever bids the most. It blinks on the map first, with the lowest bid.",
    "Walk up to bid. Walk down again to think better of it. The highest bid when time runs out buys the plot.",
    "A late bid that adds {raise} or more keeps the sale open a little longer. A smaller one doesn't, and can win at the last moment.",
];

const YOUR_TURN: &[&str] = &[
    "You have {turn} seconds, or {short} if your cat went unfed. The clock starts with your first key, or after {wait} seconds.",
    "Buy a human, equip it, and walk it out to a plot of yours. An open end of the corridor leads to the map. Repeat while time and credits last.",
    "A human still with you when time is up wanders off to look for its phone. You don't get it back.",
];

const BASE: &[&str] = &[
    "Space works anywhere in a room. Walking in does nothing.",
    "Depot: humans, {price} each. Outfitters: one for each good. No outfit, no work. {outfit} each.",
    "Survey Office: pay {survey}, then press Space on a plot to learn its Nepeta. Hearsay: pay {tip} for the odds of a walkout.",
    "The Vet: improves a human for {alloy} Alloy, then for {again} and {last}.",
    "Milk Bar: ends your turn, and pays up to {milk} credits a second left.",
];

const HUMANS: &[&str] = &[
    "On paper a human is a S.A.P.I.E.N.: a Semi-Autonomous Primate for Industry, Extraction and Nepeta.",
    "Place an equipped human on a plot of yours and it makes that good each round.",
    "If one works there already, the two change over. Pick one up to move it, or to give it another outfit.",
    "An outfit is for one job. For another job, buy another outfit. The humans say they are flexible. They are not.",
];

const VET: &[&str] = &[
    "Take a human to The Vet with {alloy} Alloy of your own. It comes back with a steel arm and a red eye, and makes {upgrade} more a round in any job.",
    "It can go twice more, for {again} and {last}, or all at once. Each upgrade increases production.",
    "At work it also adds to your standing: {first}, then {second}, then {third}. If it leaves you, that is gone too.",
    "The parts are the machine's. Neither it nor a human has complained in writing.",
];

const UNREST: &[&str] = &[
    "Unrest is one hidden number for all. Each human at work adds a little. Hunger, no Power and late work add more.",
    "As it rises, some scheme. A bubble shows it: white is uneasy, amber angry, red furious.",
    "Uneasy humans steal Alloy. Angry schemers may also stop their plot for a round.",
    "The I key stops a schemer, and Unrest falls. The X key, once a turn, stirs up a rival's human to scheme, and Unrest rises.",
];

const SOUP: &[&str] = &[
    "Unless all is calm, a round opens with soup. It takes 1 of your Nepeta for each human of yours, schemers first.",
    "A bowl on a plot shows who had some. That human stops scheming, stays in a walkout, and Unrest falls.",
    "Humans who worked late get none. A rival can still stir up one who had soup.",
    "In the auction, your need for Nepeta is what the next soup takes. The humans have not asked what is in it.",
];

const RESTRUCTURING: &[&str] = &[
    "If Unrest is high, the humans may walk out in place of the turns. {share}% of those without soup go, starting with who was stirred up or worked late.",
    "One trader after another hunts for {hunt} seconds. Get close to a human, and press Space.",
    "Any human you catch makes {tins} Rations for you. One who gets away takes up to {loot} goods from its owner.",
    "Then all is calm, and for a round a new human costs {dear}.",
];

const EVENTS: &[&str] = &[
    "After all turns finish, something happens to everyone. A flare adds {flare} to each Power plot, a quake halves Alloy. Each world also has its own disaster.",
    "Your turn may start with luck, good or bad: a few credits or goods, won or lost. The leader only has bad luck, and the last only good. Only you are told.",
    "Some rounds a beacon blinks on the map, on something the machine dropped. The first cat there gets {beacon}.",
];

const PRODUCTION: &[&str] = &[
    "First cats and humans eat, and plots take Power. So a harvest feeds the next round. Then each plot makes its goods, give or take {luck}.",
    "{crew} plots or more on the same job make 1 more each. So does a human for each visit to The Vet. Working late adds {late} for that round. In the last round nobody works late.",
];

const GOODS: &[&str] = &[
    "Rations: 1 a round for your cat and 1 for each human. The unfed don't work.",
    "Power: 1 for each plot at work, except those that make Power, and more on some worlds. Without it they make nothing.",
    "Alloy: pays The Vet. The more the store has, the more humans come to the Depot.",
    "Nepeta: a plant. It sells well, and in soup it calms humans.",
];

const AUCTION: &[&str] = &[
    "Walk to a side before it opens. Buyers start at the bottom and walk up to raise a bid. Sellers start at the top and walk down. Nobody sells what they don't have.",
    "When a buyer and a seller meet at one price, they trade a unit at a time until one steps back or runs out.",
    "In a tie the lower standing goes first.",
    "The clock runs faster while nobody moves.",
];

const STORE: &[&str] = &[
    "The store buys at the green line and sells at the red one, while its stock lasts. Between the lines, a trade with another trader is better for both of you.",
    "It buys at most {limit} units of each good from you a round.",
    "Once it is sold out, buyers may bid above the red line, and prices can go far higher.",
    "The store was the machine's. Nobody has told it to close.",
];

const PRICES: &[&str] = &[
    "A price tends to rise when a good is short, and to fall when it piles up. If everyone digs Alloy, Alloy is cheap.",
    "Nepeta goes its own way, from {cheapest} to {dearest}. Somebody off-world buys all you have, a little under the price, from an account as old as the machine. Nobody has asked.",
    "The cats left Earth for Nepeta.",
];

/// A text with each key's number in its place.
pub(super) fn filled(text: &str, numbers: &[(&str, u32)]) -> String {
    let mut text = text.to_owned();
    for (key, number) in numbers {
        if text.contains(key) {
            text = text.replace(key, &number.to_string());
        }
    }
    text
}

/// What each visit to The Vet takes, and what it adds to what a human counts for.
fn visits(rules: &Rules) -> [(&'static str, u32); 6] {
    let [alloy, again, last] = rules.turn.upgrade_alloy.map(u32::from);
    let [first, second, third] = rules.standings.upgrades.map(u32::from);
    [
        ("{alloy}", alloy),
        ("{again}", again),
        ("{last}", last),
        ("{first}", first),
        ("{second}", second),
        ("{third}", third),
    ]
}

/// Every number any page names, by its key.
pub(super) fn all_numbers(rules: &Rules) -> Vec<(&'static str, u32)> {
    [
        &numbers(rules)[..],
        &visits(rules),
        &modes::numbers(rules),
        &races::numbers(rules),
        &worlds::numbers(rules),
    ]
    .concat()
}

/// Each number that no other list has, by its key.
fn numbers(rules: &Rules) -> [(&'static str, u32); 32] {
    let seconds = |ticks: u16| u32::from(ticks) / TICKS_PER_SECOND;
    let (turn, production, market) = (&rules.turn, &rules.production, &rules.market);
    let land = |terrain, job| production.output(Some(terrain), job).map_or(0, u32::from);
    let uprising = &rules.uprising;
    let nepeta = market.good(Good::Nepeta);
    let luck = production.luck.iter().map(|it| it.unsigned_abs());
    let luck = luck.max().unwrap_or(0);
    [
        ("{plot}", rules.standings.plot.into()),
        ("{human}", rules.standings.human.into()),
        ("{fertile}", land(Terrain::Fertile, Good::Rations)),
        ("{flat}", land(Terrain::Flat, Good::Power)),
        ("{hills}", land(Terrain::Hills, Good::Alloy)),
        ("{mixed}", land(Terrain::Mixed, Good::Power)),
        ("{poor}", land(Terrain::Flat, Good::Alloy)),
        ("{rush}", seconds(rules.rush.ticks)),
        ("{turn}", seconds(turn.ticks)),
        ("{short}", seconds(turn.short_ticks)),
        ("{wait}", seconds(turn.wait_ticks)),
        ("{read}", seconds(rules.standings.read_ticks)),
        ("{raise}", market.sale.least_raise.into()),
        ("{luck}", luck.into()),
        ("{price}", turn.human_price.into()),
        ("{outfit}", turn.outfit_price.into()),
        ("{survey}", turn.survey_price.into()),
        ("{tip}", turn.tip_price.into()),
        ("{share}", uprising.share.into()),
        ("{hunt}", seconds(uprising.hunt_ticks)),
        ("{tins}", uprising.rations.into()),
        ("{loot}", uprising.loot.into()),
        ("{dear}", uprising.dearer(turn.human_price).unsigned_abs()),
        ("{flare}", rules.events.flare.into()),
        ("{beacon}", rules.beacon.credits.into()),
        ("{milk}", turn.milk_bar.into()),
        ("{crew}", production.crew.into()),
        ("{upgrade}", production.upgrade.into()),
        ("{late}", production.overwork.into()),
        ("{limit}", market.store_limit.into()),
        ("{cheapest}", nepeta.cheapest.into()),
        ("{dearest}", nepeta.dearest.into()),
    ]
}
