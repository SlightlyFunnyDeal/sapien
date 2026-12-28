//! What is written down, and for how long.

use std::fs;

use super::*;
use crate::server::visits::{DAY, Outcome, Visit, date, time};

/// 2026-12-24, at 10:54:13.
const NOW: u64 = 20_811 * DAY + 39_253;

/// Somebody waits for a new game.
fn visit() -> Visit {
    Visit {
        code: None,
        outcome: Outcome::Waits,
        comer: comer(7),
    }
}

#[test]
fn a_day_has_its_date_and_a_second_its_time() {
    for (day, expected) in [
        (0, "1970-01-01"),
        (10_956, "1999-12-31"),
        (11_016, "2000-02-29"),
        (11_017, "2000-03-01"),
        (20_811, "2026-12-24"),
        (21_243, "2028-02-29"),
        (47_540, "2100-02-28"),
        (47_541, "2100-03-01"),
    ] {
        assert_eq!(date(day), expected);
    }
    // None is left out, and none comes twice.
    let all: Vec<_> = (0..40_000).map(date).collect();
    assert!(all.is_sorted_by(|a, b| a < b));
    for (seconds, expected) in [(0, "00:00:00"), (NOW, "10:54:13"), (DAY - 1, "23:59:59")] {
        assert_eq!(time(seconds), expected);
    }
}

#[test]
fn a_visit_is_a_line_that_nobody_else_can_read() {
    use std::os::unix::fs::PermissionsExt;

    let folder = Folder::new("visits");
    let keeper = Keeper::new(&folder.0).unwrap();
    let code = Some(Code::nth(3));
    let red = Outcome::Plays(Suit::Red);
    let from = Network::of("2001:db8:1:2::3".parse().unwrap());
    let plays = Visit {
        code,
        outcome: red,
        comer: Comer { from, ..comer(7) },
    };
    keeper.note(NOW, &visit()).unwrap();
    keeper.note(NOW + 60, &plays).unwrap();
    keeper.note(NOW + DAY, &visit()).unwrap();
    let key = "SHA256:BwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwc";
    let code = Code::nth(3);
    let path = folder.0.join("visits/2026-12-24");
    let expected = [
        format!("10:54:13 ---- waits        {key} 192.0.2.7\n"),
        format!("10:55:13 {code} red          {key} 2001:db8:1:2::/64\n"),
    ];
    assert_eq!(fs::read_to_string(&path).unwrap(), expected.concat());
    assert!(folder.0.join("visits/2026-12-25").exists());
    let mode = fs::metadata(path).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
}

#[test]
fn a_visit_is_forgotten_after_two_weeks() {
    let folder = Folder::new("forgotten");
    let keeper = Keeper::new(&folder.0).unwrap();
    for days in 0..20 {
        keeper.note(NOW - days * DAY, &visit()).unwrap();
    }
    // A copy goes too, and what can't be deleted keeps nothing else.
    fs::write(folder.0.join("visits/2026-12-08.old"), "").unwrap();
    fs::create_dir(folder.0.join("visits/2026-12-01")).unwrap();
    assert!(keeper.tidy(NOW).is_err());
    fs::remove_dir(folder.0.join("visits/2026-12-01")).unwrap();
    assert!(keeper.tidy(NOW).is_ok());
    let kept = || {
        let files = fs::read_dir(folder.0.join("visits")).unwrap();
        let names = files.map(|file| file.unwrap().file_name().into_string().unwrap());
        let mut names: Vec<_> = names.collect();
        names.sort();
        names
    };
    assert_eq!(kept().len(), 14);
    assert_eq!(kept()[0], "2026-12-11");
    keeper.tidy(NOW + 13 * DAY).unwrap();
    assert_eq!(kept(), ["2026-12-24"]);
    // What was written down at midnight is two weeks old then.
    keeper.tidy(NOW + 14 * DAY).unwrap();
    assert_eq!(kept(), Vec::<String>::new());
}

#[test]
fn nobody_can_fill_the_disk_by_coming_again_and_again() {
    let folder = Folder::new("full");
    let keeper = Keeper::new(&folder.0).unwrap();
    let path = folder.0.join("visits/2026-12-24");
    fs::File::create(&path).unwrap().set_len(9_999_999).unwrap();
    for _ in 0..3 {
        keeper.note(NOW, &visit()).unwrap();
    }
    let length = fs::metadata(&path).unwrap().len();
    assert!((10_000_000..10_000_200).contains(&length), "{length}");
}

#[test]
fn the_oldest_games_go_when_they_take_up_too_much() {
    let folder = Folder::new("games");
    let keeper = Keeper::new(&folder.0).unwrap();
    let games = folder.0.join("games");
    // They only say that they are this long.
    let game = |name: &str, length| {
        let file = fs::File::create(games.join(name)).unwrap();
        file.set_len(length).unwrap();
    };
    let is_there = |name: &str| games.join(name).exists();
    game("1700000000-BKQT.game", 300_000_000);
    game("1700000001-BKQT.game", 300_000_000);
    game("1700000002-BKQT.game", 300_000_000);
    game("0-notes.txt", 900_000_000);
    keeper.tidy(NOW).unwrap();
    assert!(is_there("1700000000-BKQT.game"), "there is room");

    game("1700000003-BKQT.game", 300_000_000);
    keeper.tidy(NOW).unwrap();
    assert!(!is_there("1700000000-BKQT.game"));
    assert!(is_there("1700000001-BKQT.game"));
    assert!(is_there("1700000003-BKQT.game"));
    assert!(is_there("0-notes.txt"), "it is no game");

    // An older one that would fit doesn't stay for that.
    game("1700000000-BKQT.game", 1);
    game("1700000004-BKQT.game", 600_000_000);
    keeper.tidy(NOW).unwrap();
    assert_eq!(fs::read_dir(&games).unwrap().count(), 3);
    assert!(is_there("1700000003-BKQT.game") && is_there("1700000004-BKQT.game"));
}

/// What was written down so far, without the times, once it is this many lines. Which of
/// two that came at once is first is up to chance.
async fn noted(folder: &Folder, lines: usize) -> Vec<String> {
    let by = Instant::now() + Duration::from_secs(10);
    loop {
        let files = fs::read_dir(folder.0.join("visits")).unwrap();
        let text = files.map(|file| fs::read_to_string(file.unwrap().path()).unwrap());
        let text = text.collect::<String>();
        if text.lines().count() >= lines {
            let words = |line: &str| line[14..].split_whitespace().next().unwrap().to_owned();
            let mut noted: Vec<_> = text.lines().map(words).collect();
            noted.sort();
            return noted;
        }
        assert!(Instant::now() < by, "{text}");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

#[tokio::test]
async fn it_is_noted_who_waits_and_who_finds_no_place() {
    let folder = Folder::new("noted");
    let lobby = lobby(&folder);
    let mut first = come(&lobby, None, 1, 1).await;
    let code = room_of(&mut first).await;
    let mut inside = Vec::new();
    for who in 2..=5 {
        inside.push(come(&lobby, code, who, who.into()).await);
    }
    let all = ["full", "waits", "waits", "waits", "waits"];
    assert_eq!(noted(&folder, 5).await, all);
}

#[tokio::test]
async fn it_is_noted_who_plays_comes_late_and_comes_back() {
    let folder = Folder::new("playing");
    let lobby = lobby(&folder);
    let mut first = come(&lobby, None, 1, 1).await;
    let code = room_of(&mut first).await;
    let start = Knock::Said(1, ClientMsg::Start);
    first.to.send(start).await.unwrap();
    let mine = NEW.cat.suit.name().to_lowercase();
    assert_eq!(noted(&folder, 2).await, [&*mine, "waits"]);
    let _late = come(&lobby, code, 2, 2).await;
    let count = |all: &[String]| all.iter().filter(|word| **word == mine).count();
    let all = noted(&folder, 3).await;
    assert_eq!(
        (all.len(), count(&all)),
        (3, 1),
        "{all:?}: a suit of their own"
    );
    assert!(all.contains(&"waits".into()));
    let _back = come(&lobby, code, 1, 1).await;
    let all = noted(&folder, 4).await;
    assert_eq!((all.len(), count(&all)), (4, 2), "{all:?}");
}
