//! `offhand act --stdin` and the bound `limits.stdin_bytes` puts on what it
//! reads, in a real mode, so that a refused batch shows it ran nothing.

use std::io::Read;
use std::path::Path;

use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::fake::{FakePlatform, Received};
use offhand_core::platform::{ElementAction, ElementHandle};

use crate::act::{Outcome, run};
use crate::act_tests::observed;
use crate::args::{Cli, parse};
use crate::test_desktop::desktop;

/// Two lines that press #7 on the mail window: 16 bytes, the bound of
/// `small_stdin.toml`.
const LINES: &str = "click #7\nwait 1\n";

/// Runs `offhand act --stdin` in background mode on the mail window, with
/// the config file `config` of the test fixtures and `input` on standard
/// input.
fn act_stdin(
    platform: &mut FakePlatform,
    config: &str,
    input: &mut dyn Read,
) -> Result<Outcome, Error> {
    let (mark, _) = observed(platform, &[]);
    let config = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(config);
    let config = config.display().to_string();
    let line = [
        "act",
        "--config",
        &config,
        "--stdin",
        "--mode",
        "background",
        "--app",
        "MAIL",
        "--snapshot",
        &mark,
    ];
    let Cli::Act(args) = parse(line.into_iter().map(str::to_owned)).unwrap() else {
        panic!("expected act");
    };
    run(&args, input, |_| Ok(platform))
}

fn pressed() -> Vec<Received> {
    vec![Received::Action(ElementHandle(7), ElementAction::Press)]
}

fn assert_too_long(refused: Error, most: usize) {
    assert_eq!(refused.code, ErrorCode::InvalidCommand);
    assert_eq!(
        refused.message,
        format!(
            "standard input holds more than the {most} bytes limits.stdin_bytes allows, so no \
             line was run"
        )
    );
}

#[test]
fn input_of_exactly_the_bound_runs() {
    assert_eq!(LINES.len(), 16);
    let mut platform = desktop();
    let ran = act_stdin(&mut platform, "small_stdin.toml", &mut LINES.as_bytes()).unwrap();
    assert!(!ran.stopped());
    assert_eq!(platform.received(), pressed());
}

#[test]
fn one_byte_over_the_bound_runs_nothing() {
    let mut platform = desktop();
    // A blank line runs nothing itself, and still counts.
    let input = format!("{LINES}\n");
    let refused = act_stdin(&mut platform, "small_stdin.toml", &mut input.as_bytes());
    assert_too_long(refused.err().expect("the input is refused"), 16);
    assert!(platform.received().is_empty());
}

#[test]
fn input_that_does_not_end_is_refused() {
    let mut platform = desktop();
    let refused = act_stdin(
        &mut platform,
        "small_stdin.toml",
        &mut std::io::repeat(b' '),
    );
    assert_too_long(refused.err().expect("the input is refused"), 16);
    assert!(platform.received().is_empty());
}

/// The same 17 bytes run under the default bound, which holds 4,000,000
/// and refuses one more.
#[test]
fn the_setting_moves_the_bound() {
    let mut platform = desktop();
    let input = format!("{LINES}\n");
    act_stdin(&mut platform, "empty.toml", &mut input.as_bytes()).unwrap();
    assert_eq!(platform.received(), pressed());

    let most = 4_000_000;
    let padded = |bytes: usize| format!("{LINES}{}", " ".repeat(bytes - LINES.len()));
    let mut platform = desktop();
    act_stdin(&mut platform, "empty.toml", &mut padded(most).as_bytes()).unwrap();
    assert_eq!(platform.received(), pressed());

    let mut platform = desktop();
    let refused = act_stdin(
        &mut platform,
        "empty.toml",
        &mut padded(most + 1).as_bytes(),
    );
    assert_too_long(refused.err().expect("the input is refused"), most);
    assert!(platform.received().is_empty());
}

#[test]
fn input_that_is_not_utf8_is_a_failed_read() {
    let mut platform = desktop();
    let input = [LINES.as_bytes(), b"\xff"].concat();
    let refused = act_stdin(&mut platform, "empty.toml", &mut input.as_slice());
    let refused = refused.err().expect("the input is refused");
    assert_eq!(refused.code, ErrorCode::Io);
    assert_eq!(
        refused.message,
        "reading standard input: stream did not contain valid UTF-8"
    );
    assert!(platform.received().is_empty());
}
