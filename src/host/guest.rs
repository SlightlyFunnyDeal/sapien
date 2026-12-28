//! The server's end of a line: it plays what somebody far away asks for as they meant it.

use std::collections::VecDeque;

use super::wire::{ClientMsg, ServerMsg, Tick};
use super::{Host, Name, Phrase, SeatId, Update};
use crate::sim::{Event, Input, SEATS};

/// How many messages in a row have to be faster than the line is taken to be before it is
/// taken to be as long as the slowest of those.
const EARLY: u8 = 40;
/// The longest a line is taken to be, in ticks: 3 seconds.
const LONGEST: u8 = 60;
/// How much of what one person asks for can wait. Nobody presses that many keys in the time.
const MOST: usize = 256;
/// How much of it is played in one tick, so that nobody can fill a game's log.
const AT_ONCE: usize = 16;

/// What the people at a table bring to a tick, beside their keys.
#[derive(Debug, Clone, Default)]
pub(in crate::host) struct Company {
    /// What they go by, each at their seat.
    pub names: [Name; SEATS],
    /// What they said since the tick before.
    pub said: Vec<(SeatId, Phrase)>,
}

/// Plays a tick of `host` as `guests` meant it, each from their seat, and returns what to
/// tell each of them, with what their `company` brings. While a bot has the turn
/// or the hunt it is two ticks if `is_quick`, and one message tells of both.
pub(in crate::host) fn tick(
    host: &mut Host,
    company: &Company,
    mut guests: Vec<(SeatId, &mut Guest)>,
    is_quick: bool,
) -> Vec<ServerMsg> {
    let is_hurried = is_quick && host.is_bots_turn();
    let mut events = play(host, &mut guests);
    // The first may have ended it, and nobody's own turn starts in a hurry.
    if is_hurried && host.is_bots_turn() {
        events.extend(play(host, &mut guests));
        let now = host.log().ticks();
        for (_, guest) in &mut guests {
            guest.fast = now;
        }
    }
    let guests = guests.into_iter();
    guests
        .map(|(seat, guest)| {
            let update = Update {
                view: host.view(seat),
                events: events.clone(),
                said: company.said.clone(),
            };
            let tick = guest.tell(seat, company.names, update);
            ServerMsg::Tick(Box::new(tick))
        })
        .collect()
}

/// Plays one tick, and returns what happened in it.
fn play(host: &mut Host, guests: &mut [(SeatId, &mut Guest)]) -> Vec<Event> {
    let now = host.log().ticks();
    for (seat, guest) in guests {
        for input in guest.due(now) {
            host.handle(*seat, input);
        }
    }
    host.step()
}

/// One person who plays from far away.
///
/// They see a tick later than it is played, and their keys arrive later still. So a key is
/// played a fixed number of ticks after the one it was pressed at, the lag. A walk is then
/// as long here as it was on their screen.
#[derive(Debug, Clone, Default)]
pub struct Guest {
    /// What they asked for and the tick to play it in, oldest first.
    asked: VecDeque<(u64, Input)>,
    lag: u8,
    /// How many messages in a row took less than that, and the most ticks one of them took.
    early: u8,
    slowest: u8,
    /// The last tick that went by faster than the others.
    fast: u64,
}

impl Guest {
    /// Takes in what came before the tick `now` is played. Only what they ask for and
    /// where they are concerns a guest.
    pub fn hear(&mut self, message: &ClientMsg, now: u64) {
        let (ClientMsg::Input(_, at) | ClientMsg::At(at)) = *message else {
            return;
        };
        // Ticks that went by faster would make the line look longer than it is.
        if at >= self.fast {
            self.measure(now.saturating_sub(at));
        }
        if let ClientMsg::Input(input, _) = *message
            && self.asked.len() < MOST
        {
            let due = at.saturating_add(self.lag.into());
            // Not before it came, nor long after.
            let due = due.clamp(now, now.saturating_add(LONGEST.into()));
            self.asked.push_back((due, input));
        }
    }

    /// Takes the lag to be as long as a message that took this many ticks, or as the slowest
    /// one lately once enough of them took less.
    fn measure(&mut self, took: u64) {
        let took = took.min(LONGEST.into()) as u8;
        if took >= self.lag {
            (self.lag, self.early, self.slowest) = (took, 0, 0);
            return;
        }
        self.early += 1;
        self.slowest = self.slowest.max(took);
        if self.early == EARLY {
            (self.lag, self.early, self.slowest) = (self.slowest, 0, 0);
        }
    }

    /// Takes out what is to be played in the tick `now`, oldest first. What was asked later
    /// waits for what was asked before it.
    pub fn due(&mut self, now: u64) -> Vec<Input> {
        let due = std::iter::from_fn(|| self.asked.pop_front_if(|(due, _)| *due <= now));
        due.map(|(_, input)| input).take(AT_ONCE).collect()
    }

    /// What to tell them of a tick, if they sit in `seat` and people go by these `names`
    /// in the game's own order.
    #[must_use]
    pub fn tell(&self, seat: SeatId, mut names: [Name; SEATS], update: Update) -> Tick {
        let Update { view, events, said } = update;
        let events = events.into_iter().map(|event| event.turned_to(seat));
        let said = said.into_iter();
        let said = said.map(|(who, phrase)| (who.counted_from(seat), phrase));
        names.rotate_left(usize::from(seat.0));
        Tick {
            lag: self.lag,
            names,
            update: Update {
                view: view.turned_to(seat),
                events: events.collect(),
                said: said.collect(),
            },
        }
    }
}
