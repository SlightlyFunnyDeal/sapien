//! The `sapien` binary from outside: its answers, and its refusal to draw
//! where there is no terminal.

use std::process::{Command, Output};

fn sapien(args: &[&str]) -> Output {
    // The test harness pipes stdout, so the binary never sees a terminal.
    Command::new(env!("CARGO_BIN_EXE_sapien"))
        .args(args)
        .output()
        .expect("the binary runs")
}

#[test]
fn version_and_help_print_and_succeed() {
    let version = sapien(&["--version"]);
    assert!(version.status.success());
    assert_eq!(
        String::from_utf8_lossy(&version.stdout),
        concat!("sapien ", env!("CARGO_PKG_VERSION"), "\n")
    );
    let help = sapien(&["--help"]);
    assert!(help.status.success());
    let help = String::from_utf8_lossy(&help.stdout).into_owned();
    for option in [
        "--lag <ms>",
        "--on <host>",
        "--join <code>",
        "--data <folder>",
    ] {
        assert!(help.contains(option), "{help}");
    }
}

#[test]
fn a_bad_argument_exits_with_2_and_the_usage() {
    let output = sapien(&["--lag", "soon"]);
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("--lag takes a whole number"), "{stderr}");
    assert!(stderr.contains("Usage: sapien"), "{stderr}");
}

#[test]
fn without_a_terminal_it_refuses_and_draws_nothing() {
    let output = sapien(&[]);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty(), "it wrote to a pipe");
    assert!(String::from_utf8_lossy(&output.stderr).contains("not a terminal"));
}
