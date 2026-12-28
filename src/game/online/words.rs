//! What the bottom line says of a server and of the way there.

use super::is_replaced;
use crate::game::letters::Alphabet;
use crate::game::play::{Play, SEAT, name};
use crate::game::words::listed;
use crate::host::{Contact, Denial, Far, Greeting, Name, Sitter, Waiting};
use crate::sim::{Phase, SeatId, View};

/// Whom the game waits for, and who or what begins it.
pub(in crate::game) fn wait_for(room: &Waiting) -> String {
    if room.clock.is_some() && room.people.len() == 1 {
        return "Nobody else so far. Bots always find the time.".into();
    }
    let own = usize::from(room.you);
    let name = |(at, sitter): (usize, &Sitter)| {
        if at == own {
            "you".into()
        } else {
            sitter.called()
        }
    };
    let people = room.people.iter().enumerate();
    let first = people.clone().map(name).next().unwrap_or_default();
    let mut names: Vec<_> = people.filter(|(_, it)| !it.is_ready).map(name).collect();
    // Whoever reads it comes last, as in any polite list.
    names.sort_by_key(|name| name == "you");
    let says = if own == 0 { "say" } else { "says" };
    let who = match &names[..] {
        [] => "Everybody is ready.".into(),
        [one] if one == "you" => "You are not ready.".into(),
        [one] => format!("{one} is not ready."),
        several => format!("{} are not ready.", listed(several)),
    };
    if room.clock.is_some() {
        return format!("{who} It begins once all are, or when time is up.");
    }
    format!("{who} It begins when {first} {says} so.")
}

/// Whom everybody waits for once this player has gone on.
pub(in crate::game) fn awaited(play: &Play) -> Option<String> {
    let view = play.view();
    let late = SeatId::ALL.into_iter().filter(|seat| view.awaits(*seat));
    let late: Vec<_> = late.map(|seat| play.called(seat)).collect();
    let has_gone_on = view.ready[usize::from(SEAT.0)];
    (has_gone_on && !late.is_empty()).then(|| format!("Waiting for {}.", listed(&late)))
}

/// What becomes of the trader in `seat`, whom a bot or a person has taken over.
pub(in crate::game) fn moved(play: &Play, seat: SeatId) -> String {
    let at = usize::from(seat.0);
    let (is_named, is_person) = (play.names()[at] != Name::NONE, play.view().people[at]);
    let (who, suit) = (play.called(seat), name(seat, play.view()));
    match (is_person, is_named) {
        (false, true) => format!("{who} has left the table. A bot plays {suit}."),
        (false, false) => format!("{suit} has left the table. A bot plays on."),
        (true, true) => format!("{who} plays {suit} now. The bot has been thanked."),
        (true, false) => format!("Somebody plays {suit} now. The bot has been thanked."),
    }
}

/// Why this player can't play.
pub(super) fn denied(denial: &Denial) -> String {
    let ours = Greeting::VERSION;
    match denial {
        Denial::NoSuchGame => "The server knows no game with this code.".into(),
        Denial::Full => "People have all the chairs in that game.".into(),
        Denial::Elsewhere => {
            { "This game is open in another window of yours, and goes on there." }.into()
        }
        Denial::Closing => "The server is about to be updated. It takes no new games.".into(),
        Denial::Busy => "The server has too much to do. Try again in ten minutes.".into(),
        Denial::Banned => "You may not play on this server. It didn't say why.".into(),
        Denial::Version(theirs) if theirs == ours => {
            format!("The server has another build of version {ours}. The two don't talk.")
        }
        Denial::Version(theirs) => {
            let theirs = plain(theirs, 20);
            format!("The server has version {theirs} of the game, and this is {ours}.")
        }
    }
}

/// Text from elsewhere as the game can draw it, and not more of it than `most` letters.
pub(super) fn plain(text: &str, most: usize) -> String {
    let is_ours = |letter: &char| Alphabet::Heavy.is_drawable(letter.encode_utf8(&mut [0; 4]));
    let text: String = text.chars().filter(is_ours).take(most).collect();
    text.trim_end_matches(['.', ' ']).into()
}

/// What stands between this player and the game that `far` brings, which is at `view`, if
/// anything does.
pub(in crate::game) fn trouble(far: &Far, view: &View) -> Option<String> {
    match far.contact() {
        // How it ended is on the screen, and nothing comes after that.
        _ if view.phase == Phase::Over => None,
        Contact::Lost(_) => Some("The line is lost. Trying again.".into()),
        Contact::Denied(denial) => Some(denied(denial)),
        _ if is_replaced(view) => {
            Some("A bot has your chair. Show a paw, and it is yours again.".into())
        }
        _ if far.is_slow() => Some("The line is slow. The colony goes on without you.".into()),
        _ => None,
    }
}
