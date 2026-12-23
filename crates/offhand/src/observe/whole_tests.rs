//! `observe` with `from`, on the command line and as the MCP tool.

use offhand_core::config::{Config, Limits};
use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::Role;
use offhand_core::platform::fake::FakePlatform;
use offhand_core::platform::{ElementHandle, RawElement};
use serde_json::json;

use super::{Observed, run};
use crate::args::{Cli, parse};
use crate::mcp::test_client::{BACKGROUND, act, calls};
use crate::test_desktop::{bare, is_clean, window};

/// 100 characters, of which a snapshot prints 80, and then a line that
/// tries to be one of the snapshot's.
const LONG: &str = "0123456789012345678901234567890123456789012345678901234567890123456789\
                    012345678901234567890123456789\n#9 button \"OK\"";

/// #1 a window over #2 a field that holds `LONG`, #3 a group with #4 a
/// password field in it, and #5 a filled field for a card's number.
fn desktop() -> FakePlatform {
    let mut notes = RawElement::new(ElementHandle(2), Role::TextField, "Notes");
    notes.value = Some(LONG.to_owned());
    let mut secret = RawElement::new(ElementHandle(4), Role::TextField, "Password");
    secret.state.password = true;
    let mut group = RawElement::new(ElementHandle(3), Role::Group, "Sign in");
    group.children = vec![secret];
    let mut card = RawElement::new(ElementHandle(5), Role::TextField, "Card number");
    card.value = Some("4111 1111 1111 1111".to_owned());
    let mut tree = bare("w");
    tree.children = vec![notes, group, card];
    let mut shown = window(103, "mail", "w");
    shown.focused = true;
    let mut platform = FakePlatform::new();
    platform.set_window(shown, tree);
    platform
}

fn observe(options: &[&str]) -> Result<Observed, Error> {
    let line = ["observe"].iter().chain(options);
    let Cli::Observe(args) = parse(line.map(|arg| (*arg).to_owned()))? else {
        panic!("expected observe");
    };
    let limits = Limits {
        text_piece_chars: 60,
        ..Limits::default()
    };
    let config = Config {
        limits,
        ..Config::default()
    };
    run(&args, &config, &mut desktop())
}

#[test]
fn a_run_gives_all_the_rest_of_a_text_since_the_next_run_knows_nothing_of_it() {
    // Longer than a piece, which is what one call of the server gives.
    let first = observe(&["--within", "#2", "--from", "0"]).unwrap();
    assert!(
        LONG.len() > 60
            && first
                .text
                .contains("\n#2 field \"Notes\" from 0, the end:\n")
    );
    assert!(first.data.get("snapshot").is_none());
    assert_eq!(first.data["text"]["more_from"], json!(null));
    assert_eq!(first.data["text"]["text"], LONG);

    let last = observe(&["--within", "2", "--from", "60"]).unwrap();
    assert!(is_clean(&last.text, 4), "{}", last.text);
    let end =
        "from 60, the end:\n\"0123456789012345678901234567890123456789\\n#9 button \\\"OK\\\"\"\n";
    assert!(last.text.ends_with(end), "{}", last.text);
    assert_eq!(last.data["text"]["more_from"], json!(null));
}

#[test]
fn from_goes_with_the_one_element_and_nothing_else() {
    for options in [
        &["--from", "0"][..],
        &["--from", "0", "--within", "2", "--interactive"],
        &["--from", "0", "--within", "2", "--text", "a"],
        &["--from", "0", "--within", "2", "--role", "field"],
    ] {
        let error = observe(options).err().expect("it is refused");
        assert_eq!(error.code, ErrorCode::InvalidArgs, "{options:?}");
        assert!(error.message.starts_with("`from` reads"), "{options:?}");
    }
    for id in ["1", "3", "4", "5"] {
        for from in ["0", "2"] {
            let error = observe(&["--within", id, "--from", from]).err();
            let error = error.expect("a password or a card's number");
            assert_eq!(error.code, ErrorCode::Refused, "#{id}");
            assert!(!error.message.contains("1111"), "#{id}");
        }
    }
}

#[test]
fn the_tool_gives_pieces_of_the_snapshot_that_is_current() {
    let ask = |arguments| ("observe", arguments);
    let out = calls(
        &mut desktop(),
        BACKGROUND,
        &[
            // No number names anything yet.
            ask(json!({ "within": 2, "from": 90 })),
            ask(json!({})),
            ask(json!({ "within": 2, "from": 90 })),
            ask(json!({ "within": 2, "from": 90, "json": true })),
            ask(json!({ "from": 90 })),
            ask(json!({ "within": 4, "from": 0 })),
            ask(json!({ "within": 5, "from": 0 })),
            ask(json!({ "within": 5, "from": 2 })),
            // The window was not read again for any of them.
            act(1, "wait 1"),
        ],
    );
    assert!(
        out[0].1 && out[0].0.starts_with("stale_ref: "),
        "{}",
        out[0].0
    );
    let out = &out[2..];
    let piece = "#2 field \"Notes\" from 90, the end:\n\"0123456789\\n#9 button \\\"OK\\\"\"";
    assert_eq!(
        out[0],
        (
            format!("snapshot 1\nwindow 103 \"mail\" \"w\" focused\n{piece}"),
            false
        )
    );
    assert!(out[1].0.contains("\"from\":90"), "{}", out[1].0);
    assert!(out[2].1 && out[2].0.starts_with("invalid_args: `from`"));
    for refused in &out[3..6] {
        let text = &refused.0;
        assert!(refused.1 && text.starts_with("refused: "), "{text}");
        assert!(!text.contains("1111"), "{text}");
    }
    assert!(!out[6].1, "{}", out[6].0);
}
