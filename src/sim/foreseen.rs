//! What a view will come to once the keys that are still on their way have been played.
//! A trader far from their game sees their own cat answer at once by it.

use super::rush::Keys;
use super::{Input, Phase, Rules, SEATS, SeatId, UprisingStage, View};

/// Whose view it is: seats are counted from there.
const YOU: usize = SeatId::FIRST.0 as usize;

impl View {
    /// Goes on by a tick in which the first seat's trader asked for what is `said`. Only
    /// what that trader moves is moved, as the rules will: their cat on a turn and in a
    /// hunt, and their cursor in a land rush. The time they have to read what befell them
    /// passes too, and a pounce is taken for a miss. No deed is foreseen, no other clock,
    /// and nobody else.
    pub fn foresee(&mut self, said: impl Iterator<Item = Input>, rules: &Rules) {
        let mut held = [None; SEATS];
        held[YOU] = self.walking;
        let mut keys = Keys::holding(held);
        for input in said {
            keys.press(YOU, input);
        }
        let way = keys.held[YOU];
        self.walking = way;
        match &mut self.phase {
            Phase::LandRush(rush) => rush.point(YOU, &keys, rules.rush.step_ticks),
            Phase::Turn(turn) if turn.seat == SeatId::FIRST => {
                if turn.reading > 0 {
                    turn.reading -= 1;
                } else if let Some(way) = way {
                    turn.walk(way, &self.colony, rules);
                }
            }
            Phase::Uprising(uprising) => {
                if let UprisingStage::Hunt(hunt) = &mut uprising.stage
                    && hunt.seat == SeatId::FIRST
                    && hunt.walk(way, &rules.uprising)
                    && keys.asked[YOU].act
                {
                    hunt.rest = rules.uprising.miss_ticks;
                }
            }
            _ => {}
        }
    }
}
