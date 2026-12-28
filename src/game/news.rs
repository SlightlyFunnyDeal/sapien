//! News: what just happened, for the bottom line, each piece until it is old.

mod events;
mod harvest;
mod lines;

use std::collections::VecDeque;

use bevy_app::App;
use bevy_ecs::prelude::{Res, ResMut, Resource};

use super::online;
use super::play::{Play, SEAT};
use crate::sim::{Event, Phase, SeatId, View};
pub(in crate::game) use events::{befell, card, headline, is_good_news, what_happened};
pub(in crate::game) use harvest::harvest;
pub(in crate::game) use lines::{RISEN, refused, told};
use lines::{is_long, kind, tell};

/// How many ticks a piece of news stays on the bottom line, and how many while
/// another waits. What `is_long` and what is about the harvest stay twice as long.
const TICKS: u64 = 50;
const TICKS_IN_LINE: u64 = 30;

/// For how long something is news.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// What this client's trader did: until something else happens or they walk on.
    Passing,
    /// What befell them or the colony: until it has been told.
    Lasting,
    /// A beacon is lit: until somebody has fetched it, or the turns are over.
    Beacon,
    /// Who plays: until it has been told, and it is told in an auction too.
    Notice,
    /// What their plots made and what went wrong in it: again and again while the harvest
    /// is up.
    Harvest,
}

/// Something worth telling.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Item {
    /// Who it happened to.
    seat: SeatId,
    text: String,
    kind: Kind,
    is_long: bool,
}

/// What is on the bottom line, and what waits behind it.
#[derive(Resource, Debug, Default)]
pub(in crate::game) struct News {
    items: VecDeque<Item>,
    /// The tick the first of them is old at.
    until: u64,
}

impl News {
    /// What to tell now, and who it happened to.
    pub fn now(&self, view: &View) -> Option<(SeatId, &str)> {
        let item = self.items.front()?;
        let is_told = match &view.phase {
            // The deals are the news there.
            Phase::Auction(_) => item.kind == Kind::Notice,
            Phase::Happening { .. } => false,
            // Whoever has gone on has read it, and reads whom the others wait for.
            _ if view.ready[usize::from(SEAT.0)] => item.kind == Kind::Notice,
            _ => true,
        };
        is_told.then_some((item.seat, &*item.text))
    }

    /// Puts what just happened on the line, before what still waits to be told.
    fn told(&mut self, items: VecDeque<Item>, tick: u64) {
        // Who played from a seat before is no news once somebody else does.
        let is_old = |was: &Item| {
            let is_newer = |item: &Item| item.kind == Kind::Notice && item.seat == was.seat;
            was.kind == Kind::Notice && items.iter().any(is_newer)
        };
        self.items
            .retain(|was| was.kind != Kind::Passing && !is_old(was));
        self.items = items.into_iter().chain(self.items.drain(..)).collect();
        self.time(tick);
    }

    /// Gives the first item its time on the line.
    fn time(&mut self, tick: u64) {
        let is_alone = self.items.len() == 1;
        let ticks = if is_alone { TICKS } else { TICKS_IN_LINE };
        let first = self.items.front();
        let is_long = first.is_some_and(|it| it.is_long || it.kind == Kind::Harvest);
        self.until = tick + if is_long { 2 * ticks } else { ticks };
    }
}

/// Everything worth telling that happened this frame.
fn noted(play: &Play) -> VecDeque<Item> {
    let view = play.view();
    let mut events = play.events().to_vec();
    // What the humans did is told first: nobody has to read all of it.
    let is_first = |event: &Event| {
        matches!(
            event,
            Event::Rose(_) | Event::Stolen { .. } | Event::Sabotaged { .. }
        )
    };
    events.sort_by_key(|event| !is_first(event));
    let told = events.into_iter().filter_map(|event| {
        let (seat, text) = tell(event, view)?;
        Some(Item {
            seat,
            text,
            kind: kind(event, view),
            is_long: is_long(event),
        })
    });
    let notices = play.moved().iter().map(|seat| Item {
        seat: *seat,
        text: online::moved(play, *seat),
        kind: Kind::Notice,
        is_long: false,
    });
    notices.chain(told).collect()
}

/// Takes down what happened this frame in place of what was there, and drops what is no
/// news any more. What this client's trader did is dropped when they walk on: the next
/// room has something to say.
pub(in crate::game) fn note(play: Res<Play>, mut news: ResMut<News>) {
    let (view, tick) = (play.view(), play.ticks());
    let known = news.items.len();
    let is_event = matches!(view.phase, Phase::Happening { .. });
    let is_harvest = matches!(view.phase, Phase::Production(_));
    let walks_on = view.walking.is_some() && !play.is_bots_turn();
    news.items.retain(|item| match item.kind {
        // An event has the line to itself, and what is still news then goes on after it.
        Kind::Passing => !walks_on && !is_event,
        Kind::Harvest => is_harvest,
        Kind::Beacon => view.colony.beacon.is_some(),
        Kind::Lasting | Kind::Notice => true,
    });
    let told = noted(&play);
    if !told.is_empty() {
        news.told(told, tick);
        return;
    }
    if !is_event && news.items.len() == known {
        if tick < news.until {
            return;
        }
        let told = news.items.pop_front();
        news.items
            .extend(told.filter(|item| item.kind == Kind::Harvest));
    }
    news.time(tick);
}

pub(in crate::game) fn install(app: &mut App) {
    app.init_resource::<News>();
}

#[cfg(test)]
mod tests {
    use super::super::tests;
    use super::lines::BEACON;
    use super::*;
    use crate::sim::{Direction, Mood, PlotId, Production};

    fn item(text: &str, kind: Kind) -> Item {
        Item {
            seat: SEAT,
            text: text.into(),
            kind,
            is_long: false,
        }
    }

    fn texts(news: &News) -> Vec<&str> {
        news.items.iter().map(|item| &*item.text).collect()
    }

    #[test]
    fn what_stays_is_told_after_the_colony_s_event_and_the_rest_is_dropped() {
        let mut app = tests::app();
        tests::leave_table(&mut app);
        let is_on = |phase: &Phase| matches!(phase, Phase::Happening { .. });
        tests::run_until(&mut app, is_on);
        let items = [item("goes", Kind::Passing), item("stays", Kind::Lasting)].into();
        app.world_mut().resource_mut::<News>().items = items;
        tests::run_until(&mut app, |phase| !is_on(phase));
        let news = app.world().resource::<News>();
        let play = app.world().resource::<Play>();
        assert_eq!(news.now(play.view()), Some((SEAT, "stays")));
    }

    #[test]
    fn a_beacon_that_is_gone_is_not_told_any_more() {
        let mut app = tests::app();
        tests::leave_table(&mut app);
        tests::run_until(&mut app, |phase| matches!(phase, Phase::LandRush(_)));
        for (beacon, left) in [
            (Some(PlotId(3)), vec![BEACON, "fetched", BEACON]),
            (None, vec!["fetched"]),
        ] {
            let world = app.world_mut();
            let mut play = world.resource_mut::<Play>();
            play.stage(|view| view.colony.beacon = beacon);
            assert_eq!(
                tell(Event::BeaconLit, play.view()).is_some(),
                beacon.is_some()
            );
            let until = play.ticks() + TICKS;
            let mut news = world.resource_mut::<News>();
            // One shows, and one waits.
            let beacon = item(BEACON, Kind::Beacon);
            let fetched = item("fetched", Kind::Lasting);
            news.items = [beacon.clone(), fetched, beacon].into();
            news.until = until;
            world.run_system_cached(note).unwrap();
            assert_eq!(texts(world.resource()), left);
        }
    }

    /// Has the news noted in the harvest once all of it shows, after `change`.
    fn reaped(app: &mut App, change: impl FnOnce(&mut View)) {
        let harvest = Phase::Production(Production {
            shown: 2,
            left: 1,
            reading: Some(9),
        });
        let world = app.world_mut();
        world.resource_mut::<Play>().stage(|view| {
            view.phase = harvest;
            change(view);
        });
        world.run_system_cached(note).unwrap();
    }

    #[test]
    fn the_lines_of_a_harvest_take_turns_until_one_has_gone_on_from_it() {
        let mut app = tests::app();
        let tick = app.world().resource::<Play>().ticks();
        let mut news = app.world_mut().resource_mut::<News>();
        news.items = ["sum", "short", "stolen"]
            .map(|text| item(text, Kind::Harvest))
            .into();
        news.until = tick;
        for first in ["short", "stolen", "sum", "short"] {
            reaped(&mut app, |_| {});
            let mut news = app.world_mut().resource_mut::<News>();
            assert_eq!((news.items.len(), &*news.items[0].text), (3, first));
            assert_eq!(news.until, tick + 60, "three seconds");
            news.until = tick;
        }
        reaped(&mut app, |view| view.ready[0] = true);
        let told = |app: &App| {
            let view = app.world().resource::<Play>().view();
            let now = app.world().resource::<News>().now(view);
            now.map(|(_, text)| text.to_owned())
        };
        assert_eq!(told(&app), None);
        let notice = item("BOB has left", Kind::Notice);
        let mut news = app.world_mut().resource_mut::<News>();
        news.items.push_front(notice);
        assert_eq!(told(&app).as_deref(), Some("BOB has left"));
        reaped(&mut app, |view| view.phase = Phase::Over);
        assert_eq!(texts(app.world().resource()), ["BOB has left"]);
    }

    #[test]
    fn what_one_may_miss_stays_for_twice_as_long() {
        let mood = Event::MoodChanged {
            from: Mood::Calm,
            to: Mood::Uneasy,
        };
        let sale = Event::Auctioned {
            plot: PlotId(0),
            won: None,
        };
        let salvage = Event::BeaconLit;
        let long = [mood, sale, salvage].map(is_long);
        assert_eq!(long, [true, true, false]);
        let mut news = News::default();
        let slow = |text| Item {
            is_long: true,
            ..item(text, Kind::Lasting)
        };
        news.told([slow("mood")].into(), 0);
        assert_eq!(news.until, 100);
        news.told([slow("sale")].into(), 0);
        assert_eq!(news.until, 60);
    }

    #[test]
    fn the_result_of_a_sale_is_still_told_to_who_walks_on() {
        let mut app = tests::app();
        let plot = PlotId(0);
        let events = [
            Event::Claimed { seat: SEAT, plot },
            Event::Auctioned { plot, won: None },
        ];
        let world = app.world_mut();
        let mut play = world.resource_mut::<Play>();
        play.stage(|view| view.walking = Some(Direction::West));
        let items = events.map(|event| item("told", kind(event, play.view())));
        let sale = items[1].clone();
        let mut news = world.resource_mut::<News>();
        news.items = items.into();
        world.run_system_cached(note).unwrap();
        assert_eq!(world.resource::<News>().items, [sale]);
    }

    #[test]
    fn a_new_mood_waits_behind_whatever_happens_next() {
        let mut news = News {
            items: [item("deed", Kind::Passing), item("mood", Kind::Lasting)].into(),
            until: 0,
        };
        news.told([item("next", Kind::Passing)].into(), 0);
        assert_eq!(texts(&news), ["next", "mood"]);
        assert_eq!(news.until, TICKS_IN_LINE);
    }
}
