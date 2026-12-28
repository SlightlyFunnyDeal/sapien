use super::*;

/// When the `act`th act begins.
fn start(act: usize) -> u64 {
    ACTS[..act].iter().map(|kind| length(*kind) as u64).sum()
}

fn whom(ticks: u64) -> Vec<Walker> {
    at(ticks).0.iter().map(|placed| placed.who).collect()
}

#[test]
fn the_acts_follow_in_order_the_prod_first_and_round_again() {
    let (walkers, props) = at(0);
    assert_eq!(walkers[0].who, Walker::Upgraded);
    assert!(matches!(walkers[1].who, Walker::Cat(_)));
    assert_eq!(props.len(), 1, "the prod");
    assert_eq!(whom(start(1)).len(), Race::ALL.len(), "the cast");
    let chained = whom(start(2));
    assert_eq!(
        chained
            .iter()
            .filter(|who| **who == Walker::Upgraded)
            .count(),
        4
    );
    assert!(matches!(chained[0], Walker::Cat(_)), "a cat in front");
    assert!(matches!(chained[5], Walker::Cat(_)), "and one behind");
    assert!(
        matches!(whom(start(3))[1], Walker::Pouncing(_)),
        "the escape"
    );
    let litter = whom(start(4));
    assert!(matches!(
        litter[2],
        Walker::Seated(Cat {
            race: Race::Persian,
            ..
        })
    ));
    assert!(matches!(
        whom(start(5))[0],
        Walker::Cat(Cat {
            race: Race::Siamese,
            ..
        })
    ));
    assert!(
        matches!(whom(start(6))[..], [Walker::Pouncing(_)]),
        "the catnip"
    );
    let round = start(ACTS.len());
    assert_eq!(whom(round)[0], Walker::Upgraded, "round again");
    assert_ne!(whom(round)[1], whom(0)[1], "with another cat");
}

#[test]
fn an_act_walks_in_from_the_left_and_out_at_the_right() {
    let lead = |ticks| at(ticks).0[0].left;
    assert!(lead(0) + CAT_WIDTH <= 0, "out of sight");
    assert_eq!(lead(10) - lead(0), 10, "a pixel a tick");
    let gone = start(1) - BETWEEN as u64 - 1;
    assert!(at(gone).0.iter().all(|w| w.left >= VIEW_WIDTH - 1));
}

#[test]
fn the_escapee_runs_out_ahead_of_the_cat_and_back_again() {
    let begin = start(3);
    let (out, back) = (at(begin + 40).0, at(begin + 200).0);
    assert!(
        out[0].left > out[1].left && !out[0].faces_left,
        "ahead, going right"
    );
    assert_eq!(at(begin + 41).0[0].left - out[0].left, 2, "running");
    assert!(at(begin + 100).0.is_empty(), "a pause");
    assert!(
        back[0].left < back[1].left && back[0].faces_left,
        "ahead, going left"
    );
    assert!(back[1].left > 0 && back[1].left < VIEW_WIDTH, "in sight");
}

#[test]
fn the_persian_sits_on_the_poles_the_bearers_carry() {
    let (walkers, props) = at(start(4) + 90);
    let pole = &props[0];
    let row = (FEET - POLES - pole.top) as usize;
    let carried = |x: i32| pole.rows[row].as_bytes()[(x - pole.left) as usize] == WOOD as u8;
    assert!(
        carried(walkers[4].left) && carried(walkers[0].left + 6),
        "end to end"
    );
    assert_eq!(walkers[2].lift, POLES, "feet on the pole");
}

#[test]
fn the_prod_reaches_the_human_only_when_it_jabs_and_he_jumps() {
    let ticks = JAB_EVERY * 2;
    let reach = |ticks| {
        let (walkers, props) = at(ticks);
        let shaft = &props[0].rows[props[0].rows.len() / 2];
        let tip = props[0].left + shaft.trim_end_matches('.').len() as i32;
        (walkers[0].left - tip, walkers[0].lift)
    };
    assert_eq!(reach(ticks), (-1, 3), "touching, in the air");
    let (gap, lift) = reach(ticks + JAB_FOR);
    assert!(gap > 0 && lift == 0, "short of him, on the ground");
}

#[test]
fn the_chain_hangs_lower_between_the_necks_than_at_them() {
    let (walkers, props) = at(start(2) + 80);
    let chain = &props[0];
    let neck = FEET - 9;
    let column = |x: i32| {
        let x = (x - chain.left) as usize;
        let mut rows = chain.rows.iter().map(|row| row.as_bytes()[x]);
        chain.top + rows.position(|ink| ink != b'.').unwrap() as i32
    };
    let (front, back) = (walkers[1].left, walkers[2].left);
    assert_eq!(column(back + 5), neck);
    assert!(
        column(i32::midpoint(front, back) + 3) >= neck + 2,
        "it sags"
    );
}
