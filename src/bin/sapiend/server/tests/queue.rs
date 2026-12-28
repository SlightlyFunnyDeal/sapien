//! The queue for games with strangers: who meets whom, and what it does when a game says
//! nothing.

use std::time::Duration;

use sapien::host::{Begin, Choice, Waiting};
use sapien::sim::Mode;
use tokio::time::{sleep, timeout};

use super::*;

const OPEN: Hello = Hello {
    is_open: true,
    ..NEW
};

/// Has somebody ask for a game with strangers, from a house of their own.
async fn ask(lobby: &Arc<Lobby>, who: u8, code: Option<Code>) -> Way {
    lobby
        .enter(Hello { code, ..OPEN }, comer(who))
        .await
        .unwrap()
}

/// The code of the game somebody has come to, and whether that has begun.
async fn place(way: &mut Way) -> (Code, bool) {
    match way.from.recv().await {
        Some(ServerMsg::Waiting(Waiting { code, clock, .. })) => {
            assert!(clock.is_some());
            (code, false)
        }
        Some(ServerMsg::Begin(Begin { code, is_open, .. })) => {
            assert!(is_open);
            (code, true)
        }
        other => panic!("they are nowhere: {other:?}"),
    }
}

/// Hears on until the game begins or the room is closed to them.
async fn hears_of(way: &mut Way) -> ServerMsg {
    loop {
        match way.from.recv().await.expect("it says how it ends") {
            ServerMsg::Waiting(_) | ServerMsg::Tick(_) => {}
            other => return other,
        }
    }
}

async fn is_ready(way: &Way) {
    let ready = ClientMsg::Choose {
        what: Choice::Ready,
        is_back: false,
    };
    way.to.send(Knock::Said(way.line, ready)).await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn strangers_who_come_at_once_meet_and_a_fifth_waits_for_others() {
    let folder = Folder::new("meet");
    let lobby = lobby(&folder);
    let (one, two, three) = tokio::join!(
        ask(&lobby, 1, None),
        ask(&lobby, 2, None),
        ask(&lobby, 3, None)
    );
    let mut codes = Vec::new();
    for mut way in [one, two, three, ask(&lobby, 4, None).await] {
        codes.push(place(&mut way).await.0);
        assert!(matches!(hears_of(&mut way).await, ServerMsg::Begin(_)));
    }
    assert!(codes.iter().all(|code| *code == codes[0]), "{codes:?}");
    let (code, has_begun) = place(&mut ask(&lobby, 5, None).await).await;
    assert!(code != codes[0] && !has_begun);
}

#[tokio::test(start_paused = true)]
async fn whoever_wants_a_campaign_finds_only_others_who_do() {
    let folder = Folder::new("apart");
    let lobby = lobby(&folder);
    let mut ways = Vec::new();
    for (who, mode) in [Mode::Standard, Mode::Campaign, Mode::Quick, Mode::Campaign]
        .into_iter()
        .enumerate()
    {
        let mut hello = OPEN;
        hello.opening.mode = mode;
        ways.push(lobby.enter(hello, comer(who as u8 + 1)).await.unwrap());
    }
    let mut codes = Vec::new();
    for way in &mut ways {
        codes.push(place(way).await.0);
    }
    assert!(codes[0] == codes[2] && codes[1] == codes[3], "{codes:?}");
    assert_ne!(codes[0], codes[1]);
}

#[tokio::test(start_paused = true)]
async fn whoever_waits_comes_before_a_game_that_is_on_and_that_before_an_empty_room() {
    let folder = Folder::new("newest");
    let lobby = lobby(&folder);
    let mut one = ask(&lobby, 1, None).await;
    let mut two = ask(&lobby, 2, None).await;
    let first = place(&mut one).await.0;
    for way in [&one, &two] {
        is_ready(way).await;
    }
    assert!(matches!(hears_of(&mut one).await, ServerMsg::Begin(_)));
    let mut three = ask(&lobby, 3, None).await;
    assert_eq!(place(&mut three).await, (first, true), "a bot's seat");
    // One of them wants another game too, and somebody else finds them there.
    assert!(matches!(hears_of(&mut two).await, ServerMsg::Begin(_)));
    let mut window = ask(&lobby, 2, None).await;
    let (second, has_begun) = place(&mut window).await;
    assert!(second != first && !has_begun);
    let nothing = timeout(Duration::from_secs(2), hears_of(&mut two)).await;
    assert!(nothing.is_err(), "their first line stays: {nothing:?}");
    drop(two);
    let mut four = ask(&lobby, 4, None).await;
    assert_eq!(place(&mut four).await, (second, false));
    // The chair they left is theirs still, by the code.
    let own = Hello {
        code: Some(first),
        ..NEW
    };
    let mut back = lobby.enter(own, comer(2)).await.unwrap();
    assert_eq!(place(&mut back).await, (first, true));
}

#[tokio::test(start_paused = true)]
async fn a_cut_line_leads_back_to_the_place_and_later_to_the_queue() {
    let folder = Folder::new("cut");
    let lobby = lobby(&folder);
    let mut way = ask(&lobby, 1, None).await;
    let mut other = ask(&lobby, 2, None).await;
    let (code, _) = place(&mut way).await;
    // The game begins without the line.
    for way in [&way, &other] {
        is_ready(way).await;
    }
    drop(way);
    assert!(matches!(hears_of(&mut other).await, ServerMsg::Begin(_)));
    let mut way = ask(&lobby, 1, Some(code)).await;
    assert_eq!(place(&mut way).await, (code, true));

    // Alone in a room, which is gone soon after.
    let mut way = ask(&lobby, 5, None).await;
    let mut third = ask(&lobby, 6, None).await;
    let mut fourth = ask(&lobby, 7, None).await;
    let (own, _) = place(&mut fourth).await;
    drop((third.from.recv().await, way.from.recv().await));
    assert_ne!(own, code);
    drop(fourth);
    sleep(Duration::from_secs(7)).await;
    let mut again = ask(&lobby, 7, Some(own)).await;
    assert_ne!(place(&mut again).await.0, own);
}

#[tokio::test(start_paused = true)]
async fn a_game_that_says_nothing_holds_nobody_up_twice() {
    let folder = Folder::new("silence");
    let lobby = lobby(&folder);
    let (dead, _keeps) = channel(4);
    lobby.queue.lock().await.push(dead);
    for (who, most) in [(1, 1100), (2, 100)] {
        let start = Instant::now();
        place(&mut ask(&lobby, who, None).await).await;
        let took = start.elapsed();
        assert!(took < Duration::from_millis(most), "{who}: {took:?}");
    }
    assert_eq!(lobby.queue.lock().await.len(), 1, "only the new one");
}

#[tokio::test(start_paused = true)]
async fn games_with_strangers_count_like_others_and_none_opens_while_it_closes() {
    let folder = Folder::new("counted");
    let lobby = lobby(&folder);
    for _ in 0..MADE {
        lobby.find(&NEW, house(9)).unwrap();
    }
    let denied = |who: u8| {
        let lobby = Arc::clone(&lobby);
        async move { lobby.enter(OPEN, comer(who)).await.err() }
    };
    assert_eq!(denied(9).await, Some(Denial::Busy));
    let _one = ask(&lobby, 1, None).await;
    assert_eq!(denied(9).await, None, "somebody else made it");
    lobby.close();
    sleep(Duration::from_millis(200)).await;
    assert_eq!(denied(3).await, Some(Denial::Closing));
}

#[tokio::test(start_paused = true)]
async fn a_strangers_code_is_a_wrong_one_for_whoever_has_no_place_there() {
    let folder = Folder::new("theirs");
    let lobby = lobby(&folder);
    let (code, _) = place(&mut ask(&lobby, 1, None).await).await;
    let mut way = come(&lobby, Some(code), 2, 0).await;
    let no = |denial| Some(ServerMsg::Denied(denial));
    assert_eq!(way.from.recv().await, no(Denial::NoSuchGame));
    let wrong = (0..9).map(Code::nth).find(|other| *other != code);
    let guess = Hello { code: wrong, ..NEW };
    while lobby.find(&guess, house(0)).err() != Some(Denial::Busy) {}
    let mut way = come(&lobby, Some(code), 2, 0).await;
    assert_eq!(way.from.recv().await, no(Denial::Busy));
}

#[tokio::test(start_paused = true)]
async fn the_code_of_a_game_among_friends_leads_no_stranger_there() {
    let folder = Folder::new("friends");
    let lobby = lobby(&folder);
    let mut friend = come(&lobby, None, 1, 0).await;
    let code = room_of(&mut friend).await;
    assert_ne!(Some(place(&mut ask(&lobby, 2, code).await).await.0), code);
}

#[tokio::test(start_paused = true)]
async fn a_room_that_closes_says_so_and_is_not_asked_for_again() {
    let folder = Folder::new("last");
    let mut way = come(&lobby(&folder), None, 1, 0).await;
    let start = Instant::now();
    let last = hears_of(&mut way).await;
    assert_eq!(last, ServerMsg::Denied(Denial::NoSuchGame));
    assert!(start.elapsed() > Duration::from_mins(29), "of no key");
}
