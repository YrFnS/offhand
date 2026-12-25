//! The tool `unpause`, and what a paused session answers the other tools.

use std::time::Duration;

use offhand_core::config::{Config, Drive, Safety};
use offhand_core::error::{Error, ErrorCode};
use offhand_core::modes::Mode;
use offhand_core::platform::PersonWatch;
use serde_json::json;

use super::test_client::{BACKGROUND, act, calls, calls_on, failed, failure, observe_mail, passed};
use crate::test_desktop::desktop;

const PAUSED: &str = "refused: input that offhand did not post was seen: the person at the \
                      machine used their own mouse or keyboard, or another program posted input. \
                      The session is paused and runs no line until the person says it may go on; \
                      the tool unpause lifts the pause";
const NOT_PAUSED: &str = "refused: the session is not paused, so there is no pause to lift";

/// A config whose pause needs no grace time, whose `unpause` listens for
/// 20 ms and whose stop key's presses fit in 50 ms, so that a test waits
/// for little.
fn quick() -> Config {
    Config {
        drive: Drive {
            pause_grace_millis: 0,
            pause_quiet_millis: 20,
            ..Drive::default()
        },
        safety: Safety {
            stop_millis: 50,
            ..Safety::default()
        },
        ..Config::default()
    }
}

fn unpause() -> (&'static str, serde_json::Value) {
    ("unpause", json!({}))
}

#[test]
fn the_persons_input_pauses_a_drive_session_until_unpause() {
    let mut platform = desktop();
    // They take the mouse before the first line posts, and are still at it
    // while the first `unpause` listens.
    platform.person().acts_after(0, Duration::ZERO);
    platform.person().acts_after(0, Duration::from_millis(1));
    let script = [
        observe_mail(),
        act(1, "click #2\nclick #2"),
        ("status", json!({})),
        // Reading stays allowed, and a new snapshot lifts nothing.
        observe_mail(),
        act(2, "click #2"),
        // `resume` lifts the caller's stop, and there is none.
        ("resume", json!({})),
        act(2, "click #2"),
        unpause(),
        unpause(),
        unpause(),
        ("status", json!({})),
        act(2, "wait 1"),
    ];
    let out = calls_on(Ok(&mut platform), Mode::Drive, &quick(), &script);
    let stopped = format!("ran 0 lines\nline 1 stopped the batch: {PAUSED}\ndropped 1 line");
    assert_eq!(out[1], failed(&stopped));
    let paused = "\nsnapshot 1\npaused by the person's own mouse or keyboard, by input \
                  another program posted, or because neither can be watched; unpause lifts it \
                  when the person says so";
    assert!(!out[2].1 && out[2].0.ends_with(paused), "{out:?}");
    assert!(!out[3].1 && out[3].0.starts_with("snapshot 2\n"), "{out:?}");
    assert_eq!(out[4], failed(PAUSED));
    assert_eq!(out[5], passed("resumed"));
    assert_eq!(out[6], failed(PAUSED));
    assert_eq!(
        out[7],
        failed(
            "refused: the mouse or the keyboard was used in the 20 ms this listened, so the \
             session stays paused; it goes on when the person says so"
        )
    );
    assert_eq!(out[8], passed("unpaused"));
    assert_eq!(out[9], failed(NOT_PAUSED));
    assert!(out[10].0.ends_with("\nsnapshot 2\nrunning"), "{out:?}");
    assert!(!out[11].1 && out[11].0.starts_with("ran 1 line"), "{out:?}");
    // No call posted input: the pause came before the first event.
    assert!(platform.received().is_empty());
    // The first batch, the two `unpause` that listened, the last batch.
    let watched = [PersonWatch::Start { moves: true }, PersonWatch::End];
    assert_eq!(platform.person().asked(), [watched; 4].concat());
}

#[test]
fn unpause_lifts_a_pause_and_nothing_else() {
    assert_eq!(
        failure("unpause", json!({ "now": true })),
        "invalid_args: unknown argument `now`"
    );
    let script = [
        // No window is bound yet.
        unpause(),
        observe_mail(),
        // No session is paused in background mode.
        unpause(),
        ("stop", json!({})),
        unpause(),
        ("status", json!({})),
    ];
    let mut platform = desktop();
    let out = calls(&mut platform, BACKGROUND, &script);
    assert_eq!(out[0], failed(NOT_PAUSED));
    assert_eq!(out[2], failed(NOT_PAUSED));
    let stopped = "refused: the session is stopped; the tool resume lifts the stop";
    assert_eq!(out[4], failed(stopped));
    assert!(out[5].0.ends_with("stopped by the caller; resume lifts it"));
    assert!(platform.person().asked().is_empty(), "nothing was watched");

    // With no screen it says why, as `observe` does.
    let none = Error::new(ErrorCode::Unsupported, "no screen here");
    let out = calls_on(Err(&none), Mode::Drive, &Config::default(), &[unpause()]);
    assert_eq!(out[0], failed("unsupported: no screen here"));
}

#[test]
fn a_batch_whose_last_look_paused_the_session_says_so() {
    let mut platform = desktop();
    // The line's two looks and the one before each of its two events see
    // nothing: the person's input comes with the last event.
    platform.person().acts_after(2 + 2, Duration::ZERO);
    let script = [observe_mail(), act(1, "key tab")];
    let out = calls_on(Ok(&mut platform), Mode::Drive, &quick(), &script);
    let said = PAUSED.replacen("refused: ", "the session is now paused: ", 1);
    assert!(!out[1].1, "the line ran: {out:?}");
    assert!(out[1].0.starts_with("ran 1 line\n"), "{out:?}");
    assert_eq!(out[1].0.matches(&said).count(), 1, "{out:?}");
}

#[test]
fn a_line_that_failed_for_another_reason_is_not_told_as_paused() {
    let mut platform = desktop();
    // The watch misses the first event, so the line fails and the session
    // pauses.
    platform.person().misses_after(0);
    let script = [observe_mail(), act(1, "key tab"), act(1, "key tab")];
    let out = calls_on(Ok(&mut platform), Mode::Drive, &quick(), &script);
    let failed = "line 1 stopped the batch: io: the watch did not see the input\ndropped";
    assert!(out[1].1 && out[1].0.contains(failed), "{out:?}");
    let mut lines = out[1].0.lines();
    let why = lines.find_map(|line| line.strip_prefix("the session is now paused: "));
    let why = why.expect("a line says so");
    assert!(
        why.ends_with("; the tool unpause lifts the pause"),
        "{out:?}"
    );
    assert_eq!(out[2].0, format!("refused: {why}"));
}
