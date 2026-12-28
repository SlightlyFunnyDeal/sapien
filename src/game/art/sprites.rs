//! The sprites, as the rows of letters in `assets/sprites`.

/// The upright cat's two walking frames inside the base, drawn facing left.
/// The first is also how it stands.
pub(in crate::game) const CAT_WALK: [&str; 2] = [
    include_str!("../../../assets/sprites/cat_walk_1.txt"),
    include_str!("../../../assets/sprites/cat_walk_2.txt"),
];

/// The cat on all fours, running, drawn facing right. It wears no suit.
pub(in crate::game) const CAT_POUNCE: [&str; 2] = [
    include_str!("../../../assets/sprites/cat_pounce_1.txt"),
    include_str!("../../../assets/sprites/cat_pounce_2.txt"),
];

/// The cat asleep on an edge, breathing out and in, its head to the left. The
/// rows from the edge down are only its tail.
pub(in crate::game) const CAT_ASLEEP: [&str; 2] = [
    include_str!("../../../assets/sprites/cat_asleep_1.txt"),
    include_str!("../../../assets/sprites/cat_asleep_2.txt"),
];

/// A human holding a pole on their shoulders with both hands, in two walking
/// frames, drawn facing right.
pub(in crate::game) const HUMAN_CARRY: [&str; 2] = [
    include_str!("../../../assets/sprites/human_carry_1.txt"),
    include_str!("../../../assets/sprites/human_carry_2.txt"),
];

/// The same cat out on the map, where a plot is a place and not a tile.
pub(in crate::game) const CAT_OUTSIDE: [&str; 2] = [
    include_str!("../../../assets/sprites/cat_map_1.txt"),
    include_str!("../../../assets/sprites/cat_map_2.txt"),
];

/// The cat on all fours out on the map, running, drawn facing left.
pub(in crate::game) const CAT_HUNT: [&str; 2] = [
    include_str!("../../../assets/sprites/cat_hunt_1.txt"),
    include_str!("../../../assets/sprites/cat_hunt_2.txt"),
];

/// What a pounce raises, and what is left of whoever it lands on.
pub(in crate::game) const PUFF: &str = include_str!("../../../assets/sprites/puff.txt");
pub(in crate::game) const TIN: &str = include_str!("../../../assets/sprites/tin.txt");

/// A cushion, and a human who sees to the cat on it.
pub(in crate::game) const CUSHION: &str = include_str!("../../../assets/sprites/cushion.txt");
pub(in crate::game) const HUMAN_SERVE: &str =
    include_str!("../../../assets/sprites/human_serve.txt");
/// What such a human holds, in two moves: a leaf to fan with, a tray with a meal, a fish
/// on a rod, and a brush.
pub(in crate::game) const FAN: [&str; 2] = [
    include_str!("../../../assets/sprites/fan_1.txt"),
    include_str!("../../../assets/sprites/fan_2.txt"),
];
pub(in crate::game) const TRAY: [&str; 2] = [
    include_str!("../../../assets/sprites/tray_1.txt"),
    include_str!("../../../assets/sprites/tray_2.txt"),
];
pub(in crate::game) const FISH: [&str; 2] = [
    include_str!("../../../assets/sprites/fish_1.txt"),
    include_str!("../../../assets/sprites/fish_2.txt"),
];
pub(in crate::game) const BRUSH: [&str; 2] = [
    include_str!("../../../assets/sprites/brush_1.txt"),
    include_str!("../../../assets/sprites/brush_2.txt"),
];

/// A human's two walking frames inside the base, drawn facing right. The first
/// is also how they stand.
pub(in crate::game) const HUMAN_WALK: [&str; 2] = [
    include_str!("../../../assets/sprites/human_walk_1.txt"),
    include_str!("../../../assets/sprites/human_walk_2.txt"),
];

/// The same human out on the map.
pub(in crate::game) const HUMAN_OUTSIDE: [&str; 2] = [
    include_str!("../../../assets/sprites/human_map_1.txt"),
    include_str!("../../../assets/sprites/human_map_2.txt"),
];

/// A river's run through one plot, top to bottom. It joins the plot below.
pub(in crate::game) const RIVER: &str = include_str!("../../../assets/sprites/river.txt");
/// One mound. A Mixed plot has one and Hills have more.
pub(in crate::game) const MOUND: &str = include_str!("../../../assets/sprites/mound.txt");
/// A pond and a palm, which are what makes a plot Fertile where no river runs.
pub(in crate::game) const OASIS: &str = include_str!("../../../assets/sprites/oasis.txt");
/// Hot springs with their steam, which do the same on Volcanic.
pub(in crate::game) const SPRINGS: &str = include_str!("../../../assets/sprites/springs.txt");
/// A crack in the rock that steams, which does the same on the Ice moon.
pub(in crate::game) const VENT: &str = include_str!("../../../assets/sprites/vent.txt");
/// A greenhouse, in the letters of [`super::Art::port`] and a creeper's stem.
pub(in crate::game) const GREENHOUSE: &str = include_str!("../../../assets/sprites/greenhouse.txt");
/// The sand over a buried plot, in the letters of [`super::Art::dune`].
pub(in crate::game) const DUNE: &str = include_str!("../../../assets/sprites/dune.txt");
/// The bowl on the plot of a human who had soup, in the letters of [`super::Art::bowl`],
/// with steam in one of [`super::Art::port`].
pub(in crate::game) const BOWL: &str = include_str!("../../../assets/sprites/bowl.txt");
/// What is round the base in the Jungle and on Volcanic, over [`PORT`]: creepers on its
/// domes, and the edge of the crater. In the letters of [`super::Art::cover`].
pub(in crate::game) const CREEPERS: &str = include_str!("../../../assets/sprites/creepers.txt");
pub(in crate::game) const CRATER: &str = include_str!("../../../assets/sprites/crater.txt");
/// The wall round the base of the Penal colony with its tower and its gate, over
/// [`PORT`] and in the same letters.
pub(in crate::game) const FENCE: &str = include_str!("../../../assets/sprites/fence.txt");
/// That gate half open and open, with the ground behind it.
pub(in crate::game) const GATE: [&str; 2] = [
    include_str!("../../../assets/sprites/gate_1.txt"),
    include_str!("../../../assets/sprites/gate_2.txt"),
];
/// The base, one plot in size, in the letters of [`super::Art::port`].
pub(in crate::game) const PORT: &str = include_str!("../../../assets/sprites/port.txt");
/// The winner's crown, as wide as a cat's head.
pub(in crate::game) const CROWN: &str = include_str!("../../../assets/sprites/crown.txt");
/// The paw print of a trader who has gone on.
pub(in crate::game) const PAW: &str = include_str!("../../../assets/sprites/paw.txt");
/// The bubble over a plot whose human plots.
pub(in crate::game) const WHISPER: &str = include_str!("../../../assets/sprites/whisper.txt");
/// The salvage beacon, whose lamp is `l` and its light `r`.
pub(in crate::game) const BEACON: &str = include_str!("../../../assets/sprites/beacon.txt");
/// The ship, nose to the left, drawn for plots of 32 pixels.
pub(in crate::game) const SHIP: &str = include_str!("../../../assets/sprites/ship.txt");
/// A rock that comes in, and what flies off when it hits.
pub(in crate::game) const ROCK: &str = include_str!("../../../assets/sprites/rock.txt");
pub(in crate::game) const SHARD: &str = include_str!("../../../assets/sprites/shard.txt");
/// What the colony's events bring along: the raiders' Alloy, the union's signs and
/// what is drunk on a holiday.
pub(in crate::game) const CRATE: &str = include_str!("../../../assets/sprites/crate.txt");
pub(in crate::game) const SIGN: &str = include_str!("../../../assets/sprites/sign.txt");
pub(in crate::game) const MUG: &str = include_str!("../../../assets/sprites/mug.txt");
/// The icon a plot shows for its job, in the order of `art.ron`'s jobs.
pub(in crate::game) const JOB_ICONS: [&str; 4] = [
    include_str!("../../../assets/sprites/job_rations.txt"),
    include_str!("../../../assets/sprites/job_power.txt"),
    include_str!("../../../assets/sprites/job_alloy.txt"),
    include_str!("../../../assets/sprites/job_nepeta.txt"),
];

/// What stands along the back wall of The Vet's room.
pub(in crate::game) const VET: &str = include_str!("../../../assets/sprites/vet.txt");
/// What stands along the back wall of the Informant's room.
pub(in crate::game) const INFORMANT: &str = include_str!("../../../assets/sprites/informant.txt");
/// What stands along the back wall of the Survey Office.
pub(in crate::game) const SURVEY: &str = include_str!("../../../assets/sprites/survey.txt");
/// What stands along the back wall of the Milk Bar.
pub(in crate::game) const MILK_BAR: &str = include_str!("../../../assets/sprites/milk_bar.txt");
/// The machine, in the letters of [`super::StoryColours::machine`].
pub(in crate::game) const MACHINE: &str = include_str!("../../../assets/sprites/machine.txt");
/// A mouse that minds nothing, and what it has, in those of
/// [`super::StoryColours::props`].
pub(in crate::game) const MOUSE: &str = include_str!("../../../assets/sprites/mouse.txt");
pub(in crate::game) const PARASITE: &str = include_str!("../../../assets/sprites/parasite.txt");
/// What else the intro shows, in the same letters: who was turned down, the box, the Earth
/// as far as it shows at the bottom left, and what is outside the office.
pub(in crate::game) const DOG: &str = include_str!("../../../assets/sprites/dog.txt");
pub(in crate::game) const CROW: &str = include_str!("../../../assets/sprites/crow.txt");
pub(in crate::game) const BOX: &str = include_str!("../../../assets/sprites/box.txt");
pub(in crate::game) const EARTH: &str = include_str!("../../../assets/sprites/earth.txt");
pub(in crate::game) const CITY: &str = include_str!("../../../assets/sprites/city.txt");
/// The plant as it grows, in its pot.
pub(in crate::game) const PLANT: [&str; 5] = [
    include_str!("../../../assets/sprites/plant_1.txt"),
    include_str!("../../../assets/sprites/plant_2.txt"),
    include_str!("../../../assets/sprites/plant_3.txt"),
    include_str!("../../../assets/sprites/plant_4.txt"),
    include_str!("../../../assets/sprites/plant_5.txt"),
];
/// A human who works in the office, and one who has stopped minding, both to the right.
pub(in crate::game) const CLERK: &str = include_str!("../../../assets/sprites/clerk.txt");
pub(in crate::game) const SLUMPED: &str = include_str!("../../../assets/sprites/slumped.txt");
/// A human in one of the Depot's stalls.
pub(in crate::game) const STALLED: &str = include_str!("../../../assets/sprites/stalled.txt");
