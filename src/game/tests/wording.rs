//! What the game says: every line can be drawn in our letters, no line in
//! play names a key, and no trader is named by their temper.

use crate::game::letters::{Alphabet, wrapped};
use crate::game::manual::{Page, Topic, footer};

/// The modules that write text, and whether they speak during play.
const SOURCES: [(&str, &str, bool); 24] = [
    ("words", include_str!("../words.rs"), true),
    ("news", include_str!("../news.rs"), true),
    ("lines", include_str!("../news/lines.rs"), true),
    ("events", include_str!("../news/events.rs"), true),
    ("harvest", include_str!("../news/harvest.rs"), true),
    ("report", include_str!("../report.rs"), true),
    ("auction", include_str!("../auction/signs.rs"), true),
    ("summary", include_str!("../summary.rs"), true),
    ("table", include_str!("../summary/table.rs"), true),
    ("menu", include_str!("../menu.rs"), false),
    ("online", include_str!("../online.rs"), false),
    ("server", include_str!("../online/words.rs"), false),
    ("form", include_str!("../online/form.rs"), false),
    ("rows", include_str!("../rows.rs"), false),
    ("entries", include_str!("../entries.rs"), false),
    ("settings", include_str!("../settings.rs"), false),
    ("title", include_str!("../title.rs"), false),
    ("story", include_str!("../intro/story.rs"), false),
    ("scenes", include_str!("../intro/scenes.rs"), false),
    ("bands", include_str!("../bands.rs"), false),
    ("pause", include_str!("../pause.rs"), false),
    ("manual", include_str!("../manual/pages.rs"), false),
    ("races", include_str!("../manual/races.rs"), false),
    ("worlds", include_str!("../manual/worlds.rs"), false),
];

/// The string literals in code, without what `format!` fills in, and without
/// comments, tests and the paths `include_str!` reads.
fn literals(source: &str) -> Vec<String> {
    let code = source.split("#[cfg(test)]").next().unwrap_or_default();
    let lines = code.lines().map(str::trim);
    let lines = lines.filter(|line| !line.starts_with("//") && !line.contains("include_str!"));
    let quoted = lines.flat_map(|line| line.split('"').skip(1).step_by(2).collect::<Vec<_>>());
    quoted.map(filled).collect()
}

/// `text` with each of `format!`'s holes filled by as long a word as goes in
/// one: a colour's name, a good's or a count in words.
fn filled(text: &str) -> String {
    let mut out = String::new();
    let mut depth = 0;
    for letter in text.chars() {
        match letter {
            '{' => {
                depth += 1;
                out.push_str("PURPLE");
            }
            '}' => depth -= 1,
            _ if depth == 0 => out.push(letter),
            _ => {}
        }
    }
    out
}

#[test]
fn every_line_the_game_writes_has_our_letters() {
    for (module, source, _) in SOURCES {
        for text in literals(source) {
            assert!(Alphabet::Heavy.is_drawable(&text), "{module}: {text:?}");
        }
    }
}

#[test]
fn the_manual_s_lines_break_between_sentences_in_a_large_window() {
    for page in [Page::Cover, Page::Contents(Topic::Keys)] {
        let lines = wrapped(footer(page), 288);
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert!(lines[0].ends_with('.'), "{lines:?}");
    }
}

#[test]
fn the_phase_of_a_campaign_fits_the_top_line() {
    for part in ["NEPETA, PRICE 140", "RATIONS, PRICE 120", "RESTRUCTURING"] {
        let phase = format!("WORLD 2, ROUND 4 OF 9: {part}");
        assert_eq!(wrapped(&phase, 288).len(), 1, "{phase}");
    }
}

#[test]
fn no_line_names_a_temper_and_none_in_play_a_key() {
    let tempers = ["Steward", "Monopolist", "Agitator"];
    let keys = ["Space", "press", "Press"];
    for (module, source, in_play) in SOURCES {
        for text in literals(source) {
            let names = |named: &[&str]| named.iter().any(|name| text.contains(name));
            assert!(!names(&tempers), "{module}: {text:?}");
            if in_play {
                assert!(!names(&keys), "{module}: {text:?}");
                // The bottom band holds two rows of letters in the smallest
                // large window.
                assert!(wrapped(&text, 288).len() <= 2, "{module}: {text:?}");
            }
        }
    }
    // The longest lines put together from parts.
    for text in [
        "For sale: Mixed, fair for anything. Nepeta 4 of 4. Bids start at 1600.",
        "Mixed, fair for anything. Nepeta 4 of 4. The base is the way back in.",
        "Humans, 80 each. They come with nothing. Humans waiting: 12.",
        "Mixed, fair for anything. Nepeta 4 of 4. Nobody owns it yet.",
        "Fertile, Nepeta 4 of 4. Purple's improved human makes Rations, 12 last round.",
        "Fertile, Nepeta 4 of 4. Purple's improved human works late on Rations, 12 last round.",
        "Fertile, Nepeta 4 of 4. Purple's plot, with nobody at work.",
        "The Milk Bar pays you 180. You leave a paw print on the receipt.",
        "The bank pays you 75. You have been a customer since before banks.",
        "The bank pays you 75. It thanks you for the loan of your money.",
        "The human is at work. It holds the tool by the correct end.",
        "The human will work late. It has cancelled something called a weekend.",
        "Purple owns the most. It was counted again, at your request.",
        "The store is sold out. There was a sign, but it sold too.",
        "Penal colony, round 9 of 9. Someone is asleep in your chair.",
        "Asteroid belt, world 2 of 3, round 9 of 9. Someone is asleep in your chair.",
        "Purple did best here. Nothing of it comes along. Next is the Asteroid belt.",
        "Next is the Asteroid belt. Nobody is ahead, and each has a theory why.",
        "Next is the Asteroid belt. You are ahead by 12580, which the others have worked out.",
        "Next is the Asteroid belt. Purple is ahead by 12580, which you have worked out.",
        "The ship leaves for the Asteroid belt. The humans have been told that it returns.",
    ] {
        assert!(wrapped(text, 288).len() <= 2, "{text:?}");
    }
}
