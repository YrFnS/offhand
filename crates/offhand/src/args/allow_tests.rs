//! The arguments of `offhand allow`.

use offhand_core::error::ErrorCode;

use crate::args::{AllowArgs, Cli, Pick, parse};

#[test]
fn allow_takes_one_window_and_a_time() {
    let cli = |args: &[&str]| parse(args.iter().map(|arg| (*arg).to_owned()));
    let wanted = AllowArgs {
        pick: Pick::App("Grok Bot".to_owned()),
        minutes: 120,
        config: None,
        json: true,
    };
    let good = ["allow", "--app", "Grok Bot", "--minutes", "120", "--json"];
    assert_eq!(cli(&good), Ok(Cli::Allow(wanted)));
    assert_eq!(cli(&["allow", "--help"]), Ok(Cli::Help));
    assert!(cli(&["allow", "--app", "a", "--minutes", "480"]).is_ok());
    for wrong in [
        &["allow"][..],
        &["allow", "--app", "a"],
        &["allow", "--minutes", "5"],
        &["allow", "--app", "a", "--minutes", "0"],
        &["allow", "--app", "a", "--minutes", "481"],
        &["allow", "--app", "a", "--minutes", "-1"],
        &["allow", "--app", "a", "--title", "b", "--minutes", "5"],
        &["allow", "--app", "a", "--minutes", "5", "more"],
    ] {
        assert_eq!(
            cli(wrong).unwrap_err().code,
            ErrorCode::InvalidArgs,
            "{wrong:?}"
        );
    }
}
