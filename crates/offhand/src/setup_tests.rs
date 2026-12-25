//! What the first start says, and that only a yes changes a file.

use offhand_core::error::Error;
use offhand_core::modes::Mode;

use crate::setup::files_tests::Home;
use crate::setup::{Person, run_on};

/// Runs setup for a person who gives `answers`, or who is at no terminal.
/// Gives what they were told, their questions in it, and how it ended.
fn told(home: &Home, answers: Option<&[bool]>) -> (String, Result<(), Error>) {
    let said = std::cell::RefCell::new(String::new());
    let mut tell = |text: &str| {
        said.borrow_mut().push_str(text);
        Ok(())
    };
    let mut answers = answers.map(|answers| answers.iter().copied());
    let asks = answers.is_some();
    let mut ask = |question: &str| {
        said.borrow_mut().push_str(&format!("{question}\n"));
        let next = answers.as_mut().and_then(Iterator::next);
        Ok(next.expect("no more questions than answers"))
    };
    let mut person = Person {
        tell: &mut tell,
        ask: asks.then_some(&mut ask as _),
    };
    let ended = run_on("  yes  read\n", Mode::Background, &home.find(), &mut person);
    (said.into_inner(), ended)
}

#[test]
fn the_change_is_shown_before_the_question_and_only_a_yes_makes_it() {
    let home = Home::new("asked");
    home.write(".claude.json", "{\n  \"mine\": 1\n}\n");
    home.write(".codex/config.toml", "");
    let (said, ended) = told(&home, Some(&[false, true]));
    ended.expect("an end");
    let at = |text: &str| said.find(text).unwrap_or_else(|| panic!("{text}: {said}"));
    assert!(at("What works") < at("  yes  read"));
    assert!(at("  yes  read") < at("  +   \"mcpServers\": {"));
    assert!(at("  +   \"mcpServers\": {") < at("Connect Claude Code? [y/N]"));
    assert!(at("  + [mcp_servers.offhand]") < at("Connect Codex? [y/N]"));
    assert!(at("Not connected. Nothing was changed.") < at("Start Codex again"));
    assert_eq!(home.read(".claude.json"), "{\n  \"mine\": 1\n}\n");
    assert!(
        home.read(".codex/config.toml")
            .contains("[mcp_servers.offhand]")
    );

    // The next time Codex has it, and there is one question.
    let (said, _) = told(&home, Some(&[false]));
    assert!(said.contains("It names offhand already"), "{said}");
}

#[test]
fn with_no_terminal_it_shows_the_lines_and_changes_nothing() {
    let home = Home::new("no-terminal");
    home.write(".claude.json", "{}");
    let (said, ended) = told(&home, None);
    ended.expect("an end");
    assert!(said.contains("  + "), "{said}");
    assert!(said.contains("Nothing was changed"), "{said}");
    assert_eq!(home.read(".claude.json"), "{}");
}

#[test]
fn a_file_offhand_cannot_change_is_said_and_not_shown() {
    let home = Home::new("odd");
    home.write(".claude.json", "{ // sk-secret\n}");
    let (said, ended) = told(&home, Some(&[]));
    ended.expect("an end");
    assert!(said.contains("leaves this file alone"), "{said}");
    assert!(said.contains("--print-config"), "{said}");
    assert!(!said.contains("sk-secret"), "{said}");
}

#[test]
fn with_no_harness_it_says_where_to_go_on() {
    let (said, ended) = told(&Home::new("none"), Some(&[]));
    ended.expect("an end");
    assert!(said.contains("nothing to connect"), "{said}");
    assert!(said.contains("offhand help"), "{said}");
}

/// The whole way for a person whose file cannot be written.
#[cfg(unix)]
#[test]
fn a_write_that_fails_ends_with_an_error() {
    let home = Home::new("fails");
    into_nowhere(&home);
    let (said, ended) = told(&home, Some(&[true]));
    assert!(said.contains("Not connected: "), "{said}");
    let error = ended.expect_err("a failure");
    assert_eq!(error.message, "Cursor could not be connected");
}

/// Makes the place of Cursor's file one that nothing can be written to: a
/// link into a folder that is not there.
#[cfg(unix)]
fn into_nowhere(home: &Home) {
    home.write(".cursor/other", "");
    let link = home.0.join(".cursor/mcp.json");
    std::os::unix::fs::symlink(home.0.join("gone/mcp.json"), link).expect("a link");
}
