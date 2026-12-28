//! The launcher's tests: what each command line asks for, and how large a page
//! draws the game.

use std::time::Duration;

use super::args::{Launch, lag_in_query, launch, parse_lag};
use super::fit::font_px;

fn asks(args: &[&str]) -> Result<Launch, String> {
    launch(&args.iter().map(ToString::to_string).collect::<Vec<_>>())
}

fn play(millis: u64) -> Launch {
    Launch::Play {
        lag: Duration::from_millis(millis),
        server: None,
        folder: None,
    }
}

#[test]
fn a_server_is_named_and_a_code_only_with_one() {
    let there = |code: Option<&str>| {
        let code = code.map(|code| code.parse().unwrap());
        Ok(Launch::Play {
            lag: Duration::ZERO,
            server: Some(("den:22".into(), code)),
            folder: None,
        })
    };
    assert_eq!(asks(&["--on", "den:22"]), there(None));
    assert_eq!(asks(&["--on=den:22", "--join=kmrt"]), there(Some("KMRT")));
    assert_eq!(
        asks(&["--join", "KMRT", "--on", "den:22"]),
        there(Some("KMRT"))
    );
    for (args, why) in [
        (&["--join", "KMRT"][..], "--join needs --on"),
        (&["--on", "den", "--lag", "5"], "no --lag"),
        (&["--on"], "--on takes a server"),
        (&["--on", "-v"], "--on takes a server"),
        (&["--on", "a b"], "den.lan:22 or [2001:db8::7]:22."),
        (&["--on", "den", "--join", "KM"], "four letters"),
    ] {
        let refused = asks(args).unwrap_err();
        assert!(refused.contains(why), "{refused}");
    }
}

#[test]
fn a_window_can_have_a_folder_of_its_own() {
    let folder = Some("/tmp/with a space".into());
    let there = Ok(Launch::Play {
        lag: Duration::ZERO,
        server: None,
        folder,
    });
    assert_eq!(asks(&["--data", "/tmp/with a space"]), there);
    assert_eq!(asks(&["--data=/tmp/with a space"]), there);
    for args in [&["--data"][..], &["--data="]] {
        assert_eq!(asks(args), Err("--data takes a folder".into()));
    }
}

#[test]
fn no_arguments_play_here() {
    assert_eq!(asks(&[]), Ok(play(0)));
}

#[test]
fn lag_says_how_far_away_in_either_spelling() {
    assert_eq!(asks(&["--lag", "150"]), Ok(play(150)));
    assert_eq!(asks(&["--lag=150"]), Ok(play(150)));
    assert_eq!(asks(&["--lag", "0"]), Ok(play(0)));
    assert_eq!(asks(&["--lag", "2000"]), Ok(play(2000)));
}

#[test]
fn a_lag_that_is_missing_negative_huge_or_not_a_number_is_refused() {
    for args in [
        &["--lag"][..],
        &["--lag", "-5"],
        &["--lag", "2001"],
        &["--lag", "soon"],
        &["--lag="],
        &["--lag", "99999999999999999999999"],
    ] {
        assert!(asks(args).is_err(), "{args:?}");
    }
    assert_eq!(parse_lag("1.5"), None);
}

#[test]
fn help_and_version_win_over_what_follows_them() {
    assert_eq!(asks(&["--help"]), Ok(Launch::Help));
    assert_eq!(asks(&["-h", "--lag", "nonsense"]), Ok(Launch::Help));
    assert_eq!(asks(&["--version"]), Ok(Launch::Version));
    assert_eq!(asks(&["-V"]), Ok(Launch::Version));
}

#[test]
fn anything_else_is_refused_by_name() {
    assert_eq!(asks(&["--fast"]), Err("unexpected argument: --fast".into()));
    assert!(asks(&["--lag", "5", "extra"]).is_err());
}

#[test]
fn a_page_s_address_says_how_far_away_and_nonsense_says_here() {
    assert_eq!(lag_in_query("?lag=150"), Duration::from_millis(150));
    assert_eq!(lag_in_query("?seed=7&lag=50"), Duration::from_millis(50));
    assert_eq!(lag_in_query("lag=20"), Duration::from_millis(20));
    for query in [
        "",
        "?",
        "?lag=",
        "?lag=soon",
        "?lag=9999",
        "?flag=150",
        "?LAG=150",
    ] {
        assert_eq!(lag_in_query(query), Duration::ZERO, "{query}");
    }
}

#[test]
fn a_page_s_cells_are_on_whole_pixels_and_its_grid_is_as_large_as_can_be_read() {
    // A window, the display's scale, and how many of the display's pixels are as wide as
    // a cell.
    for (window, ratio, pixel) in [
        // The large grid.
        ((1920.0, 950.0), 1.0, 5.0),
        ((1152.0, 736.0), 1.0, 4.0),
        ((1707.0, 850.0), 1.5, 6.0),
        ((1440.0, 790.0), 2.0, 8.0),
        // With more cells than 16 bits can count.
        ((5120.0, 1330.0), 1.0, 7.0),
        ((1440.0, 2430.0), 1.0, 5.0),
        // The smallest, as the large one would be too fine.
        ((1151.0, 736.0), 1.0, 7.0),
        ((1152.0, 735.0), 1.0, 8.0),
        ((1366.0, 650.0), 1.0, 7.0),
        ((1536.0, 730.0), 1.25, 10.0),
        ((1280.0, 640.0), 1.5, 11.0),
        // No window.
        ((0.0, 0.0), 1.0, 1.0),
    ] {
        let size = f64::from(font_px(window, ratio)) * ratio;
        assert!((size - 2.0 * pixel).abs() < 1e-4, "{window:?}: {size}");
    }
}
