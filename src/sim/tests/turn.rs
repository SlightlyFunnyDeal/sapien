//! A turn: the clock, the base's rooms, the way out and back, and what the key
//! does in each place.

use super::*;

/// Your turn, with everyone else's after it.
fn turn() -> Game {
    let mut game = game();
    leave_table(&mut game);
    game.colony.order = SeatId::ALL;
    until(&mut game, |phase| matches!(phase, Phase::Turn(_)));
    game
}

/// Stands your cat in the middle of a room.
fn in_room(game: &mut Game, room: Room) {
    the_turn(game).place = Place::Port(room.floor().middle());
}

/// Stands your cat in the middle of a plot.
fn on_plot(game: &mut Game, plot: PlotId) {
    the_turn(game).place = Place::Map(plot.middle());
}

/// Presses the key, and returns what came of it and what your cat then has.
fn act(game: &mut Game) -> (Vec<Event>, Hands) {
    let events = game.step(&[(YOU, Input::Act)]);
    (events, the_turn(game).hands)
}

const EQUIPPED: Hands = Hands::human(Some(Good::Alloy), 0);

fn credits(game: &Game) -> i32 {
    game.colony.holding(YOU).credits
}

#[test]
fn the_clock_starts_with_the_first_key_or_after_five_seconds() {
    let full = Rules::standard().turn.ticks;
    let mut game = turn();
    idle(&mut game, 50);
    assert_eq!(the_turn(&mut game).left(), full);
    game.step(&[(RIVAL, Input::Act)]);
    assert!(matches!(the_turn(&mut game).clock, Clock::Waiting(_)));
    game.step(&[(YOU, Input::Walk(None))]);
    assert_eq!(the_turn(&mut game).clock, Clock::Running(full - 1));

    let mut game = turn();
    idle(&mut game, u32::from(Rules::standard().turn.wait_ticks));
    assert!(matches!(the_turn(&mut game).clock, Clock::Waiting(0)));
    idle(&mut game, 1);
    assert_eq!(the_turn(&mut game).clock, Clock::Running(full - 1));
}

#[test]
fn a_key_held_since_before_the_turn_starts_the_clock() {
    let mut game = turn();
    game.walking[0] = Some(Direction::East);
    idle(&mut game, 1);
    assert!(matches!(the_turn(&mut game).clock, Clock::Running(_)));
}

#[test]
fn an_unfed_cat_has_a_shorter_turn() {
    let mut game = turn();
    game.colony.holding_mut(RIVAL).is_unfed = true;
    until(
        &mut game,
        |phase| matches!(phase, Phase::Turn(it) if it.seat == RIVAL),
    );
    assert_eq!(
        the_turn(&mut game).left(),
        Rules::standard().turn.short_ticks
    );
}

#[test]
fn a_turn_ends_on_time_counting_the_last_seconds() {
    let mut game = turn();
    game.step(&[(YOU, Input::Walk(None))]);
    // An upgrade doesn't save it.
    the_turn(&mut game).hands = Hands::human(Some(Good::Alloy), 1);
    let events = idle(&mut game, u32::from(Rules::standard().turn.ticks) - 1);
    let mut expected = [5, 4, 3, 2, 1].map(Event::Countdown).to_vec();
    expected.push(Event::Strayed(YOU));
    assert_eq!(events, expected);
    assert_eq!(the_turn(&mut game).seat, RIVAL);
    assert_eq!(the_turn(&mut game).hands, Hands::Empty);
}

#[test]
fn every_seat_has_its_turn_in_order_and_then_plots_produce() {
    let mut game = turn();
    game.colony.order = [3, 1, 0, 2].map(SeatId);
    the_turn(&mut game).seat = SeatId(3);
    for seat in [1, 0, 2] {
        until(
            &mut game,
            |phase| matches!(phase, Phase::Turn(turn) if turn.seat == SeatId(seat)),
        );
    }
    until(&mut game, |phase| matches!(phase, Phase::Production(_)));
}

#[test]
fn the_port_sells_a_human_and_equips_it() {
    let mut game = turn();
    in_room(&mut game, Room::Depot);
    let (events, hands) = act(&mut game);
    assert_eq!(
        (events, hands),
        (vec![did(Deed::Buy)], Hands::human(None, 0))
    );
    assert_eq!((credits(&game), game.colony.depot), (620, 11));
    let (events, _) = act(&mut game);
    assert_eq!(events, [refused(Refusal::HandsFull)]);
    for (job, left) in [(Good::Alloy, 595), (Good::Nepeta, 570)] {
        in_room(&mut game, Room::Outfitter(job));
        let (events, hands) = act(&mut game);
        assert_eq!(events, [did(Deed::Equip(job))]);
        assert_eq!((hands, credits(&game)), (Hands::human(Some(job), 0), left));
        let (events, _) = act(&mut game);
        assert_eq!(events, [refused(Refusal::Done)]);
    }
    assert_eq!(credits(&game), 570);
}

#[test]
fn the_port_refuses_what_cannot_be_had() {
    let mut game = turn();
    in_room(&mut game, Room::Outfitter(Good::Power));
    assert_eq!(act(&mut game).0, [refused(Refusal::NoHuman)]);
    game.colony.depot = 0;
    in_room(&mut game, Room::Depot);
    assert_eq!(act(&mut game).0, [refused(Refusal::NoHumansLeft)]);
    game.colony.depot = 1;
    for (room, hands, price) in [
        (Room::Depot, Hands::Empty, 80),
        (Room::Outfitter(Good::Power), Hands::human(None, 0), 25),
        (Room::Survey, Hands::Empty, 20),
    ] {
        in_room(&mut game, room);
        the_turn(&mut game).hands = hands;
        game.colony.holding_mut(YOU).credits = price - 1;
        assert_eq!(act(&mut game).0, [refused(Refusal::TooDear)], "{room:?}");
        game.colony.holding_mut(YOU).credits = price;
        assert!(matches!(act(&mut game).0[..], [Event::Did { .. }]));
        assert_eq!(credits(&game), 0);
    }
    the_turn(&mut game).place = Place::Port(CORRIDOR.middle());
    assert_eq!(act(&mut game).0, [refused(Refusal::Nothing)]);
}

#[test]
fn the_milk_bar_ends_the_turn_and_pays_for_the_time_left() {
    let wins = |left: u16, hands| {
        let mut wins = Vec::new();
        for seed in 0..200 {
            let mut game = turn();
            game.chance.milk_bar = Dice::new(seed, 5);
            in_room(&mut game, Room::MilkBar);
            the_turn(&mut game).clock = Clock::Running(left);
            the_turn(&mut game).hands = hands;
            let events = game.step(&[(YOU, Input::Act)]);
            let Event::Won { seat: YOU, credits } = events[0] else {
                panic!("{events:?}");
            };
            assert_eq!(self::credits(&game), 700 + credits);
            assert_eq!(the_turn(&mut game).seat, RIVAL, "the turn is over");
            let strays = events.contains(&Event::Strayed(YOU));
            assert_eq!(strays, hands != Hands::Empty);
            wins.push(credits);
        }
        (*wins.iter().min().unwrap(), *wins.iter().max().unwrap())
    };
    let (least, most) = wins(600, Hands::Empty);
    assert!(
        (1..10).contains(&least) && (110..=120).contains(&most),
        "{least} to {most}"
    );
    assert_eq!(wins(10, EQUIPPED), (1, 1), "always something");
}

#[test]
fn both_ends_of_the_corridor_lead_out_and_the_base_s_plot_leads_back() {
    for (way, back, column) in [
        (Direction::West, Direction::East, 3),
        (Direction::East, Direction::West, 5),
    ] {
        let mut game = turn();
        game.step(&[(YOU, Input::Walk(Some(way)))]);
        let mut ticks = 0;
        while matches!(the_turn(&mut game).place, Place::Port(_)) {
            idle(&mut game, 1);
            ticks += 1;
        }
        assert!(
            (35..=45).contains(&ticks),
            "half the corridor in two seconds"
        );
        let Place::Map(at) = the_turn(&mut game).place else {
            panic!();
        };
        assert_eq!(PlotId::under(at), PlotId::at(column, 2));
        idle(&mut game, 5);
        assert!(matches!(the_turn(&mut game).place, Place::Map(_)));
        game.step(&[(YOU, Input::Walk(Some(back)))]);
        idle(&mut game, 6);
        let Place::Port(Position { x, y }) = the_turn(&mut game).place else {
            panic!("it went back in");
        };
        assert_eq!(y, CORRIDOR_WAY);
        let near_end = if column == 3 { x } else { 144 * SUBPIXELS - x };
        assert!(near_end < 20 * SUBPIXELS, "in at the end it came from: {x}");
    }
}

/// A turn of yours in a base on this plot, walking this way for a while.
fn walked(port: PlotId, place: Place, way: Direction, ticks: u32) -> Place {
    let mut game = turn();
    game.colony.port = port;
    the_turn(&mut game).place = place;
    game.step(&[(YOU, Input::Walk(Some(way)))]);
    idle(&mut game, ticks);
    the_turn(&mut game).place
}

#[test]
fn a_base_at_the_edge_has_one_way_out_and_in() {
    let (east, corner) = (PlotId::at(8, 2), PlotId::at(0, 4));
    let corridor = Place::Port(Position {
        x: 72 * SUBPIXELS,
        y: CORRIDOR_WAY,
    });
    for (port, shut, open, stops) in [
        (east, Direction::East, Direction::West, 133..=134),
        (corner, Direction::West, Direction::East, 9..=10),
    ] {
        let Place::Port(at) = walked(port, corridor, shut, 100) else {
            panic!("it can't walk out where there is no map");
        };
        assert!(
            stops.contains(&(at.x / SUBPIXELS)),
            "up to the wall: {at:?}"
        );
        assert_eq!(at.y, CORRIDOR_WAY);
        let Place::Map(at) = walked(port, corridor, open, 50) else {
            panic!("the other end leads out");
        };
        assert_eq!(PlotId::under(at).row(), port.row());
        // From above, on the side where the wall is.
        let aside = if port == east { 6 } else { -6 };
        let above = Position {
            x: port.middle().x + aside * SUBPIXELS,
            y: port.middle().y - 12 * SUBPIXELS,
        };
        let Place::Port(at) = walked(port, Place::Map(above), Direction::South, 3) else {
            panic!("the base's plot leads in from anywhere");
        };
        let from_open = if port == east {
            at.x
        } else {
            144 * SUBPIXELS - at.x
        };
        assert!(from_open < 4 * SUBPIXELS, "in at the open end: {at:?}");
    }
}

#[test]
fn a_human_is_placed_changed_over_and_picked_up_on_your_own_plot() {
    let mut game = turn();
    let mine = own(&mut game, YOU, Terrain::Hills, None);
    game.colony.plot_mut(mine).produced = 3;
    on_plot(&mut game, mine);
    assert_eq!(act(&mut game).0, [refused(Refusal::Nothing)]);
    the_turn(&mut game).hands = Hands::human(None, 0);
    assert_eq!(act(&mut game).0, [refused(Refusal::Unequipped)]);
    the_turn(&mut game).hands = EQUIPPED;
    assert_eq!(
        act(&mut game),
        (vec![did_on(mine, Deed::Place)], Hands::Empty)
    );
    let plot = *game.colony.plot(mine);
    assert_eq!((plot.job(), plot.produced), (Some(Good::Alloy), 0));
    the_turn(&mut game).hands = Hands::human(Some(Good::Power), 0);
    assert_eq!(act(&mut game), (vec![did_on(mine, Deed::Place)], EQUIPPED));
    assert_eq!(game.colony.plot(mine).job(), Some(Good::Power));
    the_turn(&mut game).hands = Hands::Empty;
    let power = Hands::human(Some(Good::Power), 0);
    assert_eq!(act(&mut game), (vec![did_on(mine, Deed::PickUp)], power));
    assert_eq!(game.colony.plot(mine).human, None);
}

#[test]
fn nothing_is_placed_or_picked_up_on_another_s_plot() {
    let mut game = turn();
    let theirs = own(&mut game, RIVAL, Terrain::Hills, Some(Good::Alloy));
    on_plot(&mut game, theirs);
    assert_eq!(act(&mut game).0, [refused(Refusal::Nothing)]);
    the_turn(&mut game).hands = EQUIPPED;
    assert_eq!(act(&mut game).0, [refused(Refusal::NotYours)]);
    let nobodys = PlotId(44);
    on_plot(&mut game, nobodys);
    assert_eq!(act(&mut game).0, [refused(Refusal::NotYours)]);
    assert_eq!(game.colony.plot(nobodys).human, None);
}

#[test]
fn a_survey_tells_only_its_trader_how_rich_any_plot_is() {
    let mut game = turn();
    in_room(&mut game, Room::Survey);
    assert_eq!(act(&mut game).1, Hands::Survey);
    assert_eq!(credits(&game), 680);
    let theirs = own(&mut game, RIVAL, Terrain::Flat, None);
    on_plot(&mut game, theirs);
    assert_eq!(
        act(&mut game),
        (vec![did_on(theirs, Deed::Read)], Hands::Empty)
    );
    let known = |seat| {
        let plots = game.view(seat).colony.plots;
        let known = plots.iter().enumerate();
        let known = known.filter_map(|(at, plot)| Some((at, plot.richness?)));
        known.collect::<Vec<_>>()
    };
    let index = usize::from(theirs.0);
    assert_eq!(known(YOU), [(index, game.secrets.richness[index])]);
    for seat in [1, 2, 3, 9] {
        assert_eq!(known(SeatId(seat)), []);
    }
    the_turn(&mut game).hands = Hands::Survey;
    assert_eq!(act(&mut game).0, [refused(Refusal::Done)]);
}

#[test]
fn the_vet_upgrades_a_human_three_times_for_more_alloy_each_time() {
    let mut game = turn();
    in_room(&mut game, Room::Vet);
    assert_eq!(act(&mut game).0, [refused(Refusal::NoHuman)]);
    let alloy = |game: &Game| game.colony.holding(YOU).stock[Good::Alloy as usize];
    for job in [None, Some(Good::Power)] {
        the_turn(&mut game).hands = Hands::human(job, 0);
        for (had, takes) in [(0, 3), (1, 5), (2, 7)] {
            game.colony.holding_mut(YOU).stock[Good::Alloy as usize] = takes - 1;
            assert_eq!(act(&mut game).0, [refused(Refusal::NoAlloy)], "{had}");
            game.colony.holding_mut(YOU).stock[Good::Alloy as usize] = takes;
            let upgraded = (vec![did(Deed::Upgrade)], Hands::human(job, had + 1));
            assert_eq!(act(&mut game), upgraded);
            assert_eq!(alloy(&game), 0);
        }
        game.colony.holding_mut(YOU).stock[Good::Alloy as usize] = 99;
        let done = (vec![refused(Refusal::Rebuilt)], Hands::human(job, 3));
        assert_eq!(act(&mut game), done);
        assert_eq!(alloy(&game), 99);
    }
    assert_eq!(credits(&game), 700, "credits are no good there");
}

#[test]
fn an_upgrade_stays_with_its_human() {
    let mut game = turn();
    let mine = own(&mut game, YOU, Terrain::Hills, Some(Good::Alloy));
    let upgraded = |job| Hands::human(Some(job), 2);
    the_turn(&mut game).hands = upgraded(Good::Power);
    in_room(&mut game, Room::Outfitter(Good::Rations));
    assert_eq!(act(&mut game).1, upgraded(Good::Rations), "in a new job");
    on_plot(&mut game, mine);
    assert_eq!(act(&mut game).1, EQUIPPED, "the plain one comes out");
    let at_work = |game: &Game| game.colony.plot(mine).human.map(|it| it.upgrades);
    assert_eq!(at_work(&game), Some(2));
    assert_eq!(act(&mut game).1, upgraded(Good::Rations), "and back");
    assert_eq!(at_work(&game), Some(0));
    act(&mut game);
    the_turn(&mut game).hands = Hands::Empty;
    assert_eq!(act(&mut game).1, upgraded(Good::Rations), "picked up");
    assert_eq!(at_work(&game), None);
}

#[test]
fn a_deed_in_a_turn_s_last_tick_still_says_where() {
    let mut game = turn();
    let mine = own(&mut game, YOU, Terrain::Hills, None);
    on_plot(&mut game, mine);
    let turn = the_turn(&mut game);
    (turn.hands, turn.clock) = (EQUIPPED, Clock::Running(1));
    let events = game.step(&[(YOU, Input::Act)]);
    assert!(events.contains(&did_on(mine, Deed::Place)), "{events:?}");
    assert!(!matches!(&game.phase, Phase::Turn(turn) if turn.seat == YOU));
}
