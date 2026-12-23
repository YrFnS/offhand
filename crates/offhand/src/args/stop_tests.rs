//! The arguments of `offhand stop` and `offhand agents`.

use std::path::PathBuf;

use offhand_core::error::{Error, ErrorCode};

use crate::args::{Cli, ListArgs, StopArgs, parse};

fn cli(args: &[&str]) -> Result<Cli, Error> {
    parse(args.iter().map(|arg| (*arg).to_owned()))
}

#[test]
fn stop_takes_one_number_or_all() {
    let stop = |number, config: Option<&str>, json| {
        let config = config.map(PathBuf::from);
        Ok(Cli::Stop(StopArgs {
            number,
            id: None,
            config,
            json,
        }))
    };
    assert_eq!(cli(&["stop", "2"]), stop(Some(2), None, false));
    assert_eq!(cli(&["stop", "--json", "--all"]), stop(None, None, true));
    let with = cli(&["stop", "--config", "c.toml", "3"]);
    assert_eq!(with, stop(Some(3), Some("c.toml"), false));
    assert_eq!(cli(&["stop", "2", "--help"]), Ok(Cli::Help));
    let one = cli(&["stop", "2", "--id", "1af"]);
    let wanted = StopArgs {
        number: Some(2),
        id: Some("1af".into()),
        ..StopArgs::default()
    };
    assert_eq!(one, Ok(Cli::Stop(wanted)));
    // Nobody is stopped by a line that does not say whom it means.
    for wrong in [
        &["stop"][..],
        &["stop", "--json"],
        &["stop", "2", "--all"],
        &["stop", "2", "3"],
        &["stop", "two"],
        &["stop", "-1"],
        &["stop", "--every"],
        &["stop", "2", "--id"],
        &["stop", "--all", "--id", "1af"],
        &["stop", "--id", "1af"],
        &["stop", "--config"],
    ] {
        assert_eq!(
            cli(wrong).unwrap_err().code,
            ErrorCode::InvalidArgs,
            "{wrong:?}"
        );
    }
}

#[test]
fn agents_takes_the_options_of_a_list() {
    let wanted = ListArgs {
        config: Some(PathBuf::from("c.toml")),
        json: true,
    };
    let parsed = cli(&["agents", "--json", "--config", "c.toml"]);
    assert_eq!(parsed, Ok(Cli::Agents(wanted)));
    assert_eq!(
        cli(&["agents", "2"]).unwrap_err().code,
        ErrorCode::InvalidArgs
    );
}
