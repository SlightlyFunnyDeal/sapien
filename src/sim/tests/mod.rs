//! The rules' own tests: walking, the files they read, and what holds for
//! any game.

mod beacon;
mod disaster;
mod earshot;
mod edge;
mod happening;
mod incident;
mod journey;
mod mode;
mod opening;
mod port;
mod production;
mod reading;
mod round;
mod rush;
mod soup;
mod turn;
mod turned;
mod unrest;
mod upkeep;
mod uprising;
mod world;

use super::dice::Dice;
use super::*;

const YOU: SeatId = SeatId(0);
const RIVAL: SeatId = SeatId(1);

const ALL_DIRECTIONS: [Direction; 8] = [
    Direction::North,
    Direction::NorthEast,
    Direction::East,
    Direction::SouthEast,
    Direction::South,
    Direction::SouthWest,
    Direction::West,
    Direction::NorthWest,
];

/// A person in the default cat.
const PERSON: Seat = Seat::Person(Cat {
    race: Race::Orange,
    suit: Suit::Red,
});

/// A game at the table before its first round, with one person in it.
fn game() -> Game {
    opened([PERSON, Seat::Bot, Seat::Bot, Seat::Bot], 7)
}

/// The rules in a world where every race is as good as the next.
fn even() -> Rules {
    let races = [Edge::default(); 9];
    let rules = Rules::standard();
    Rules { races, ..rules }
}

/// A game with these seats at the table before its first round, the ship
/// landed. No race has an edge.
fn opened(seats: [Seat; SEATS], seed: u64) -> Game {
    let mut game = Game::new(even(), &World::of(WorldId::Temperate), seats, seed);
    until(&mut game, |phase| matches!(phase, Phase::Standings { .. }));
    game
}

/// Leaves the first table, and the one person sees the ship off at once.
fn leave_table(game: &mut Game) {
    game.step(&[(YOU, Input::Act)]);
    game.step(&[(YOU, Input::Act)]);
}

/// A game in its first round's land rush, with this much Unrest.
fn rushing(unrest: i32) -> Game {
    let mut game = game();
    leave_table(&mut game);
    game.secrets.unrest = unrest;
    game
}

/// Starts a turn of yours with the cat at `place`.
fn your_turn_at(game: &mut Game, place: Place) {
    let mut turn = Turn::new(YOU, &game.colony, &game.rules);
    turn.place = place;
    game.phase = Phase::Turn(turn);
}

/// Runs `ticks` with nobody pressing anything new.
fn idle(game: &mut Game, ticks: u32) -> Vec<Event> {
    (0..ticks).flat_map(|_| game.step(&[])).collect()
}

/// Runs a tick with nobody pressing anything but to go on from an event and a harvest
/// once they have seen it.
fn go_on(game: &mut Game) -> Vec<Event> {
    if game.phase.is_pause() {
        game.step(&SeatId::ALL.map(|seat| (seat, Input::Act)))
    } else {
        game.step(&[])
    }
}

/// Runs a game like that until `is_there`.
fn until(game: &mut Game, is_there: impl Fn(&Phase) -> bool) -> Vec<Event> {
    let mut events = Vec::new();
    for _ in 0..20_000 {
        if is_there(&game.phase) {
            return events;
        }
        events.extend(go_on(game));
    }
    panic!("it never came to that: {:?}", game.phase);
}

/// The plot with this terrain that is `nth` in order, given to `seat`.
fn own(game: &mut Game, seat: SeatId, terrain: Terrain, human: Option<Good>) -> PlotId {
    let is_one = |plot: &&Plot| plot.terrain == Some(terrain) && plot.owner.is_none();
    let plots = &game.colony.plots;
    let index = plots.iter().position(|plot| is_one(&plot)).unwrap();
    give(game, PlotId(index as u8), seat, human);
    PlotId(index as u8)
}

/// Gives a plot to `seat`, with somebody at work on this job or nobody.
fn give(game: &mut Game, plot: PlotId, seat: SeatId, human: Option<Good>) {
    let plot = game.colony.plot_mut(plot);
    (plot.owner, plot.human) = (Some(seat), human.map(Worker::new));
}

/// What each of `plots` made, once everything has shown.
fn made(game: &mut Game, plots: &[PlotId]) -> Vec<u8> {
    until(game, |phase| matches!(phase, Phase::Auction(_)));
    let made = |plot: &PlotId| game.colony.plot(*plot).produced;
    plots.iter().map(made).collect()
}

fn walk(from: Position, direction: Direction, ticks: u32) -> Position {
    let speed = Rules::standard().walk_speed;
    (0..ticks).fold(from, |at, _| at.stepped(direction, speed).on_map())
}

#[test]
fn the_shipped_rules_walk_at_36_pixels_a_second() {
    let per_second = i32::from(Rules::standard().walk_speed) * TICKS_PER_SECOND as i32;
    assert_eq!((per_second + SUBPIXELS / 2) / SUBPIXELS, 36);
}

#[test]
fn every_direction_moves_the_way_its_axes_say_and_as_far() {
    let start = PlotId(22).middle();
    let speed = i64::from(Rules::standard().walk_speed);
    for direction in ALL_DIRECTIONS {
        let end = walk(start, direction, 1);
        let (x, y) = (end.x - start.x, end.y - start.y);
        assert_eq!((x.signum(), y.signum()), direction.axes(), "{direction:?}");
        assert_eq!(Direction::from_axes(x, y), Some(direction));
        assert!(x == 0 || y == 0 || x.abs() == y.abs(), "{direction:?}");
        let squared = i64::from(x * x + y * y);
        let about = (speed - 1) * (speed - 1)..=(speed + 1) * (speed + 1);
        assert!(about.contains(&squared), "{direction:?}: {squared}");
    }
    assert_eq!(Direction::from_axes(0, 0), None);
}

#[test]
fn walking_stops_at_the_edges() {
    let start = PlotId(22).middle();
    let pixels = |at: Position| (at.x / SUBPIXELS, at.y / SUBPIXELS);
    assert_eq!(pixels(walk(start, Direction::SouthEast, 1000)), (140, 79));
    assert_eq!(pixels(walk(start, Direction::NorthWest, 1000)), (4, 8));
}

/// The next number of a simple shift register.
const fn shift(state: &mut u32) -> usize {
    *state ^= *state << 13;
    *state ^= *state >> 17;
    *state ^= *state << 5;
    *state as usize
}

/// Everyone's inputs for a tick, at random.
fn mash(state: &mut u32) -> Vec<(SeatId, Input)> {
    let mut next = || shift(state);
    let mut inputs = Vec::new();
    // One seat more than there are.
    for seat in 0..5 {
        match next() % 24 {
            0 => inputs.push((SeatId(seat), Input::Walk(None))),
            1 | 2 => inputs.push((SeatId(seat), Input::Act)),
            5 => inputs.push((SeatId(seat), Input::Overwork)),
            6 => inputs.push((SeatId(seat), Input::Inspect)),
            7 => inputs.push((SeatId(seat), Input::Incite)),
            3 | 4 => {
                let way = ALL_DIRECTIONS[next() % ALL_DIRECTIONS.len()];
                inputs.push((SeatId(seat), Input::Walk(Some(way))));
            }
            _ => {}
        }
    }
    inputs
}

/// Puts four humans of each trader's to work, on land that every world has enough of.
fn staff(game: &mut Game) {
    let land = [Terrain::Flat, Terrain::Mixed].repeat(8);
    for (seat, land) in SeatId::ALL.repeat(4).into_iter().zip(land) {
        own(game, seat, land, Some(Good::Power));
    }
}

#[test]
fn mashing_keys_never_breaks_a_rule_and_plays_the_same_twice() {
    let play = |seed: u32| {
        let seats = [PERSON; SEATS];
        let mut rules = Rules::standard();
        // Every other game has humans at work from the start, who rise a lot.
        let is_restless = seed.is_multiple_of(2);
        if is_restless {
            rules.uprising.from = -2500;
            rules.uprising.reach = 60;
        }
        let world = World::of(WorldId::ALL[seed as usize % WorldId::ALL.len()]);
        let port = usize::from(world.port().0);
        let mut game = Game::new(rules, &world, seats, seed.into());
        if is_restless {
            staff(&mut game);
        }
        let mut keys = seed + 1;
        let mut events = Vec::new();
        for _ in 0..12_000 {
            events.extend(game.step(&mash(&mut keys)));
            let colony = &game.colony;
            assert!(colony.depot >= 0 && colony.store.iter().all(|units| *units >= 0));
            for holding in &colony.holdings {
                assert!(holding.credits >= 0 && holding.stock.iter().all(|units| *units >= 0));
            }
            assert!(
                colony
                    .plots
                    .iter()
                    .all(|it| it.human.is_none() || it.owner.is_some())
            );
            assert!(game.secrets.unrest >= 0);
            assert_eq!(colony.plots[port].owner, None, "nobody owns the port");
        }
        (events, game)
    };
    let (mut rounds, mut caught) = (0, 0);
    for seed in 0..14 {
        let (events, game) = play(seed);
        rounds += game.colony.round;
        if seed < 3 {
            assert_eq!((&events, &game), (&play(seed).0, &play(seed).1));
        }
        let placed = |event: &Event| matches!(event, Event::Claimed { .. });
        assert!(events.iter().any(placed), "seed {seed} got somewhere");
        caught += events
            .iter()
            .filter(|it| matches!(it, Event::Caught { .. }))
            .count();
    }
    assert!(rounds > 24, "{rounds} rounds");
    assert!(caught > 0, "nobody ever caught anyone");
}

#[test]
fn an_input_for_a_seat_that_does_not_exist_is_ignored() {
    let (mut one, mut other) = (game(), game());
    one.step(&[(SeatId(4), Input::Act), (SeatId(200), Input::Act)]);
    other.step(&[]);
    assert_eq!(one, other);
    assert_eq!(one.view(SeatId(200)).walking, None);
}

#[test]
fn a_rules_file_with_a_missing_or_unknown_value_is_an_error() {
    let shipped = include_str!("../../../assets/rules.ron");
    let refused = |from: &str, to: &str| {
        assert!(shipped.contains(from), "{from}");
        Rules::from_ron(&shipped.replace(from, to)).is_err()
    };
    assert!(refused("walk_speed: 461,", ""));
    assert!(refused("walk_speed: 461,", "walk_speed: 461, wings: 2,"));
    assert!(refused("walk_speed: 461", "walk_speed: -1"));
    assert!(refused("crossing_ticks: 55", "crossing_ticks: 0"));
    assert!(refused("alloy_per_arrival: 4", "alloy_per_arrival: 0"));
    assert!(Rules::from_ron("not ron").is_err());
}

/// The turn being taken.
fn the_turn(game: &mut Game) -> &mut Turn {
    match &mut game.phase {
        Phase::Turn(turn) => turn,
        other => panic!("{other:?}"),
    }
}

/// The last turn of a round with luck and the colony's events taken out, so the
/// next tick produces.
fn before(luck: i8) -> Game {
    let mut game = game();
    leave_table(&mut game);
    until(&mut game, |phase| matches!(phase, Phase::Turn(_)));
    let last = game.colony.order[3];
    let turn = the_turn(&mut game);
    (turn.seat, turn.clock) = (last, Clock::Running(1));
    game.rules.production.luck = [luck; 5];
    game.secrets.deck.clear();
    for holding in &mut game.colony.holdings {
        holding.stock = [50, 50, 0, 0];
    }
    game
}

const fn did(deed: Deed) -> Event {
    Event::Did {
        seat: YOU,
        deed,
        plot: None,
    }
}

/// You did this out on `plot`.
const fn did_on(plot: PlotId, deed: Deed) -> Event {
    Event::Did {
        seat: YOU,
        deed,
        plot: Some(plot),
    }
}

const fn refused(refusal: Refusal) -> Event {
    Event::Refused { seat: YOU, refusal }
}

/// The human at work on a plot.
fn worker(game: &mut Game, plot: PlotId) -> &mut Worker {
    game.colony.plot_mut(plot).human.as_mut().unwrap()
}
