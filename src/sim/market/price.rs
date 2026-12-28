//! What a good costs, before anyone bids for it.

use crate::sim::colony::{Colony, Good};
use crate::sim::dice::Dice;
use crate::sim::rules::Rules;

/// `share` percent of `amount`.
pub(in crate::sim) const fn percent(amount: i32, share: u16) -> i32 {
    amount * share as i32 / 100
}

/// The market price of `good` for the round: halfway from the last one to what
/// demand over supply makes of its base price, or wherever its swing takes it.
pub(in crate::sim) fn next_price(
    good: Good,
    colony: &Colony,
    rules: &Rules,
    dice: &mut Dice,
) -> i32 {
    let last = colony.prices[good as usize];
    let needs = colony.demands(good, rules);
    let rules = rules.market.good(good);
    if rules.swing > 0 {
        let way = dice.roll(2 * usize::from(rules.swing) + 1) as i32;
        return rules.bounded(last - i32::from(rules.swing) + way);
    }
    let supply = colony.in_hand(good) + colony.store[good as usize];
    rules.price_after(last, needs, supply)
}
