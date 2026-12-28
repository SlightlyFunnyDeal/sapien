//! What people are counted by, and how many games can come from one network.

use super::*;
use crate::server::tally::Tally;

#[test]
fn a_network_is_an_address_or_the_64_bits_an_ipv6_one_begins_with() {
    let of = |text: &str| Network::of(text.parse().unwrap());
    for (address, network) in [
        ("192.0.2.7", "192.0.2.7"),
        ("::ffff:192.0.2.7", "192.0.2.7"),
        ("2001:db8:1:2:3:4:5:6", "2001:db8:1:2::/64"),
        ("::1", "::/64"),
    ] {
        assert_eq!(of(address).to_string(), network);
        assert_eq!(Network::read(network), Some(of(address)));
    }
    assert_ne!(of("2001:db8:1:2::1"), of("2001:db8:1:3::1"));
    assert_ne!(of("192.0.2.7"), of("192.0.2.6"));
}

#[test]
fn larger_networks_can_be_named_and_nonsense_can_not() {
    let read = |text: &str| Network::read(text).map(|it| it.to_string());
    for (text, network) in [
        ("192.0.2.77/24", "192.0.2.0/24"),
        ("192.0.2.7/32", "192.0.2.7"),
        ("0.0.0.0/0", "0.0.0.0/0"),
        ("2001:db8:1:2::3/48", "2001:db8:1::/48"),
        ("::/0", "::/0"),
        ("2001:db8:1:2::3/128", "2001:db8:1:2::/64"),
    ] {
        assert_eq!(read(text).as_deref(), Some(network));
    }
    for text in [
        "",
        "/",
        "den.lan",
        "192.0.2.7/33",
        "192.0.2.7/-1",
        "192.0.2.7/256",
        "2001:db8::/129",
        "::ffff:192.0.2.0/120",
        "192.0.2.7:2222",
    ] {
        assert_eq!(read(text), None, "{text}");
    }
}

#[test]
fn a_tally_counts_for_each_and_forgets_who_has_nothing_left() {
    let tally = Tally::new(2);
    let mine = [tally.take('a'), tally.take('a')];
    assert!(mine.iter().all(Option::is_some));
    assert!(tally.take('a').is_none());
    let theirs = tally.take('b');
    assert!(theirs.is_some());
    drop(mine);
    assert!(tally.take('a').is_some());
    // All who came would add up.
    for whose in 'c'..='z' {
        drop(tally.take(whose));
    }
    let left = format!("{tally:?}");
    assert_eq!(left.matches("()").count(), 2, "{left}");
    assert!(left.contains("'b'") && left.contains("'z'"), "{left}");
}

#[tokio::test(start_paused = true)]
async fn a_network_can_only_make_so_many_games_and_others_still_can() {
    let folder = Folder::new("made");
    let lobby = lobby(&folder);
    for _ in 0..MADE {
        lobby.find(&NEW, house(0)).unwrap();
    }
    tokio::time::sleep(Duration::from_secs(30)).await;
    assert_eq!(lobby.find(&NEW, house(0)).err(), Some(Denial::Busy));
    assert!(lobby.find(&NEW, house(1)).is_ok());
    // Nobody ever came into them.
    tokio::time::sleep(Duration::from_secs(62)).await;
    assert!(lobby.find(&NEW, house(0)).is_ok());
}

#[tokio::test(start_paused = true)]
async fn whoever_has_a_place_gets_back_in_whatever_others_in_their_network_guessed() {
    let folder = Folder::new("shut");
    let lobby = lobby(&folder);
    let mut way = come(&lobby, None, 1, 0).await;
    let right = room_of(&mut way).await;
    let wrong = (0..9).map(Code::nth).find(|code| Some(*code) != right);
    let guess = Hello { code: wrong, ..NEW };
    for _ in 0..GUESSES {
        let denial = lobby.find(&guess, house(0)).err();
        assert_eq!(denial, Some(Denial::NoSuchGame));
    }
    assert_eq!(lobby.find(&guess, house(0)).err(), Some(Denial::Busy));
    let busy = Some(ServerMsg::Denied(Denial::Busy));
    let mut stranger = come(&lobby, right, 2, 0).await;
    assert_eq!(stranger.from.recv().await, busy, "as for a wrong code");
    room_of(&mut come(&lobby, right, 3, 1).await).await;
    // Their line is cut, and the game has noticed that.
    drop(way);
    tokio::time::sleep(Duration::from_secs(1)).await;
    room_of(&mut come(&lobby, right, 1, 0).await).await;
}

#[tokio::test(start_paused = true)]
async fn a_wrong_code_counts_for_ten_minutes() {
    let folder = Folder::new("late");
    let lobby = lobby(&folder);
    let code = Some(Code::nth(0));
    let guess = |at| lobby.find(&Hello { code, ..NEW }, house(at)).err();
    let (wrong, busy) = (Some(Denial::NoSuchGame), Some(Denial::Busy));
    assert_eq!(guess(0), wrong);
    tokio::time::sleep(Duration::from_mins(5)).await;
    assert!((1..GUESSES).all(|_| guess(0) == wrong));
    lobby.forget();
    assert_eq!(guess(0), busy);
    // Then the first one is too long ago, and a moment later the others are.
    tokio::time::sleep(Duration::from_mins(5)).await;
    lobby.forget();
    assert_eq!((guess(0), guess(0)), (wrong.clone(), busy));
    tokio::time::sleep(Duration::from_mins(10)).await;
    lobby.forget();
    assert!((0..GUESSES).all(|_| guess(0) == wrong));
}
