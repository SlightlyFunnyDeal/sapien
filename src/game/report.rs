//! The report on an uprising: how each trader did, for the box over the map.

use super::overlay::Said;
use super::play::{Play, name};
use super::words::some;
use crate::sim::{Good, Haul, Phase, SeatId, Uprising, UprisingStage, View};

/// The report's lines while it is out, and none before and after. Every line of
/// its table is as long as the others, so they stay in line in the middle.
pub(in crate::game) fn lines(play: &Play) -> Vec<Said> {
    let view = play.view();
    let Phase::Uprising(uprising) = &view.phase else {
        return Vec::new();
    };
    if !matches!(uprising.stage, UprisingStage::Report { .. }) {
        return Vec::new();
    }
    let mut lines = vec![Said::new("Workforce restructured", true), blank()];
    lines.push(in_table(row(["", "Caught", "Rations", "Missing"]), false));
    lines.extend(table(uprising, view).map(|row| in_table(row, true)));
    lines.push(blank());
    lines.push(Said::new("The rest have been given soup", false));
    if view.colony.round < play.rules().rounds {
        let price = view.colony.human_price;
        lines.push(Said::new(format!("Humans cost {price} next round"), false));
    } else {
        lines.push(Said::new("No further action is planned", false));
    }
    lines
}

fn blank() -> Said {
    in_table(" ".into(), false)
}

const fn in_table(text: String, is_bright: bool) -> Said {
    Said {
        text,
        is_bright,
        is_table: true,
    }
}

fn row([who, caught, rations, missing]: [&str; 4]) -> String {
    format!("{who:<6}{caught:>7}{rations:>8}  {missing:<9}")
}

/// A line for each trader, in the order of the seats.
fn table(uprising: &Uprising, view: &View) -> impl Iterator<Item = String> {
    SeatId::ALL.into_iter().map(|seat| {
        let haul = uprising.hauls[usize::from(seat.0)];
        let (caught, rations) = (haul.caught.to_string(), haul.rations.to_string());
        row([name(seat, view), &caught, &rations, &missing(haul)])
    })
}

/// What left with whoever got away: a good by its name, and several as a number.
fn missing(haul: Haul) -> String {
    let goods = Good::ALL.into_iter().zip(haul.taken);
    let mut taken = goods.filter(|(_, units)| *units > 0);
    match (taken.next(), taken.next()) {
        (None, _) => "-".into(),
        (Some((good, units)), None) => some(good, units),
        _ => format!("{} goods", haul.taken.iter().sum::<i32>()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_missing_is_named_when_it_is_one_good_and_counted_when_more() {
        let missing = |taken| {
            missing(Haul {
                taken,
                ..Haul::default()
            })
        };
        assert_eq!(missing([0; 4]), "-");
        assert_eq!(missing([1, 0, 0, 0]), "1 Ration");
        assert_eq!(missing([0, 0, 6, 0]), "6 Alloy");
        assert_eq!(missing([1, 3, 0, 2]), "6 goods");
        let widest = row(["Purple", "11", "22", "66 Nepeta"]);
        let head = row(["", "Caught", "Rations", "Missing"]);
        assert_eq!(widest.len(), head.len());
    }
}
