use std::path::PathBuf;

use offhand_core::error::ErrorCode;
use offhand_core::modes::Mode;

use crate::args::{ActArgs, Cli, parse};

fn cli(args: &[&str]) -> Result<Cli, offhand_core::error::Error> {
    parse(args.iter().map(|arg| (*arg).to_owned()))
}

#[test]
fn no_arguments_shows_help() {
    assert_eq!(cli(&[]).unwrap(), Cli::Help);
    assert_eq!(cli(&["--help"]).unwrap(), Cli::Help);
    assert_eq!(cli(&["--version"]).unwrap(), Cli::Version);
    assert_eq!(cli(&["act", "wait 1", "-h"]).unwrap(), Cli::Help);
}

#[test]
fn act_reads_lines_and_options_in_any_order() {
    let parsed = cli(&[
        "act", "click #1", "--json", "--mode", "drive", "wait 5", "--config", "c.toml",
    ])
    .unwrap();
    assert_eq!(
        parsed,
        Cli::Act(ActArgs {
            lines: vec!["click #1".to_owned(), "wait 5".to_owned()],
            stdin: false,
            mode: Some(Mode::Drive),
            config: Some(PathBuf::from("c.toml")),
            json: true,
        })
    );
}

#[test]
fn double_dash_ends_the_options() {
    let Cli::Act(parsed) = cli(&["act", "--", "--json"]).unwrap() else {
        panic!("expected act");
    };
    assert_eq!(parsed.lines, ["--json"]);
    assert!(!parsed.json);
}

#[test]
fn act_wants_lines_or_stdin_but_not_both() {
    assert!(cli(&["act", "--stdin"]).is_ok());
    for bad in [&["act"][..], &["act", "--stdin", "wait 5"][..]] {
        assert_eq!(cli(bad).unwrap_err().code, ErrorCode::InvalidArgs);
    }
}

#[test]
fn rejects_what_it_does_not_know() {
    for bad in [
        &["fly"][..],
        &["act", "--fast", "wait 5"][..],
        &["act", "--mode"][..],
        &["act", "--mode", "turbo", "wait 5"][..],
    ] {
        assert_eq!(cli(bad).unwrap_err().code, ErrorCode::InvalidArgs);
    }
}
