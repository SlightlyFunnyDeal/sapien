//! What only a game at the other end of a line has: other people, and a line that can
//! fail.

use std::time::Duration;

use super::source::Source;
use super::{Play, SEAT};
use crate::game::online;
use crate::host::{Code, Far, Name, Phrase};
use crate::sim::{Opening, Phase, SEATS, SeatId, World};

impl Play {
    /// Plays the game that `far` brings, which was opened with `opening` and has begun.
    /// The next one is here again, opened like this one before.
    ///
    /// # Panics
    ///
    /// Panics if the game's first view has been taken already.
    pub fn join(&mut self, mut far: Far, opening: Opening) {
        let anywhere = opening.rules(&self.given);
        let first = far.next(&anywhere).pop();
        let first = first.expect("a view comes with the opening").view;
        let started = (self.opening, self.players);
        let mut play = Self {
            source: Source::Far(Box::new(far)),
            rules: anywhere.on(&World::of(first.colony.world)),
            anywhere,
            before: first.clone(),
            now: first,
            ..Self::with(&self.given, started, self.seed, Duration::ZERO)
        };
        play.stock.take(&play.now);
        self.put_on(play);
    }

    /// What stands between this client and the game, if anything does.
    pub fn trouble(&self) -> Option<String> {
        online::trouble(self.source.far()?, &self.now)
    }

    /// Whether the server wants no more of this client.
    pub fn is_shut(&self) -> bool {
        self.source.far().is_some_and(Far::is_denied)
    }

    /// Whether nothing more comes: the last round is over, or this client is shut out.
    pub fn is_finished(&self) -> bool {
        self.now.phase == Phase::Over || self.is_shut()
    }

    /// The code of the game, to come back to it, if a server has it.
    pub fn code(&self) -> Option<Code> {
        self.source.far()?.code()
    }

    /// Whether it is a game with strangers, to which the code only leads this player.
    pub fn is_open(&self) -> bool {
        self.source.far().is_some_and(Far::is_open)
    }

    /// What the people at the table go by, this player first. Nobody has a name in a game
    /// that is here.
    pub fn names(&self) -> [Name; SEATS] {
        self.source.far().map_or([Name::NONE; SEATS], Far::names)
    }

    /// Whether the next game with the same people has begun, wherever this player still is.
    pub fn has_next_begun(&self) -> bool {
        self.source.far().is_some_and(Far::has_begun)
    }

    /// Whether this client goes on without a key: the next game has begun, or this one was
    /// over while the line was cut, and there are no standings to read.
    pub fn is_taken_along(&self) -> bool {
        let is_done = self.source.far().is_some_and(Far::is_done);
        self.has_next_begun() || is_done && self.now.phase != Phase::Over
    }

    /// Takes in what people say while the final standings are up. They wait for another
    /// game by then. Whoever came for that one had no seat here, and is not heard.
    pub(super) fn hear_room(&mut self) {
        if let Source::Far(far) = &mut self.source {
            let heard = far.take_heard().into_iter();
            let heard = heard.filter_map(|(_, seat, phrase)| Some((seat?, phrase)));
            self.heard.extend(heard);
        }
    }

    /// Whether the game is one to come back to: it is not over, and as far as this client
    /// knows the server has it still.
    pub fn goes_on(&self) -> bool {
        self.now.phase != Phase::Over && !self.source.far().is_some_and(online::is_gone)
    }

    /// Takes the seat back if a bot plays for this client. Returns whether one did.
    pub fn come_back(&mut self) -> bool {
        let is_shut = self.is_shut();
        match &mut self.source {
            Source::Far(far) if !is_shut && online::is_replaced(&self.now) => {
                far.back();
                true
            }
            _ => false,
        }
    }

    /// What to call the trader in `seat` where it is about who plays them: what that person
    /// goes by, or the colour of their suit.
    pub fn called(&self, seat: SeatId) -> String {
        self.names()[usize::from(seat.0)].or(self.cat(seat).suit)
    }

    /// The rivals who have another player since the tick before, a bot or a person.
    pub(super) fn changed_hands(&self) -> impl Iterator<Item = SeatId> + use<> {
        let (before, now) = (self.before.people, self.now.people);
        let is_new = move |at: &usize| before[*at] != now[*at];
        let rivals = SeatId::ALL.into_iter().filter(|seat| *seat != SEAT);
        rivals.filter(move |seat| is_new(&usize::from(seat.0)))
    }

    /// The rivals who have another player since this frame began.
    pub fn moved(&self) -> &[SeatId] {
        &self.moved
    }

    /// What people said since this frame began, and from which seat.
    pub fn heard(&self) -> &[(SeatId, Phrase)] {
        &self.heard
    }

    /// Says something to everybody, where there is anybody.
    pub fn speak(&mut self, phrase: Phrase) {
        if let Source::Far(far) = &mut self.source {
            far.speak(phrase);
        }
    }
}
