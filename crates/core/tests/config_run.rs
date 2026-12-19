//! The `[run]` settings are a contract: their names, defaults and bounds.

use std::collections::BTreeMap;

use offhand_core::config::{Config, Run};
use offhand_core::error::ErrorCode;

#[test]
fn the_defaults_bound_a_task_and_the_golden_file_names_each() {
    let config = Config::from_toml("").expect("an empty config is valid");
    let run = Run {
        max_steps: 30,
        no_progress_turns: 3,
        ask_again: 2,
        instructions: String::new(),
        app_notes: BTreeMap::new(),
    };
    assert_eq!(config.run, run);
    let golden = include_str!("golden/defaults.toml");
    let golden: toml::Table = golden.parse().expect("the golden defaults are TOML");
    let named = golden.get("run").and_then(toml::Value::as_table);
    assert_eq!(named.map(toml::Table::len), Some(5));
}

#[test]
fn a_file_changes_one_and_leaves_the_others() {
    let run = Config::from_toml("[run]\nmax_steps = 5")
        .expect("a valid config")
        .run;
    assert_eq!(run.max_steps, 5);
    assert_eq!(run.no_progress_turns, Run::default().no_progress_turns);
    assert_eq!(run.ask_again, Run::default().ask_again);
}

#[test]
fn each_number_is_held_to_its_bounds_by_name() {
    for (key, least, most) in [
        ("max_steps", 1_usize, 1000_usize),
        ("no_progress_turns", 1, 100),
        ("ask_again", 0, 10),
    ] {
        for inside in [least, most] {
            let text = format!("[run]\n{key} = {inside}");
            assert!(Config::from_toml(&text).is_ok(), "{text}");
        }
        let outside = [least.checked_sub(1), Some(most + 1)];
        for outside in outside.into_iter().flatten() {
            let error = Config::from_toml(&format!("[run]\n{key} = {outside}"))
                .expect_err("a value out of bounds is refused");
            assert_eq!(error.code, ErrorCode::InvalidConfig);
            assert_eq!(
                error.message,
                format!("run.{key} must be at least {least} and at most {most}")
            );
        }
    }
}

#[test]
fn a_typo_in_the_table_is_an_error() {
    let error = Config::from_toml("[run]\nmax_step = 5").expect_err("no such key");
    assert_eq!(error.code, ErrorCode::InvalidConfig);
}

#[test]
fn the_persons_notes_load_as_written() {
    let text = "[run]\ninstructions = \"\"\"\nWrite dates as 2026-12-19.\nNever close a tab.\n\"\"\"\n\n\
                [run.app_notes]\n\"Character Map\" = \"Pick from the Arial font.\"\n\
                mail = \"Drafts are in the left list.\"\n";
    let run = Config::from_toml(text).expect("a valid config").run;
    assert_eq!(
        run.instructions,
        "Write dates as 2026-12-19.\nNever close a tab.\n"
    );
    assert_eq!(run.app_notes.len(), 2);
    // An app's note is found by its name with case folded, as `--app`
    // finds a window; another app has none.
    assert_eq!(
        run.app_note("character map"),
        Some(("Character Map", "Pick from the Arial font."))
    );
    assert_eq!(
        run.app_note("MAIL"),
        Some(("mail", "Drafts are in the left list."))
    );
    assert_eq!(run.app_note("Notepad"), None);
    assert_eq!(run.app_note(""), None);
    // The whole name, not a part of it: "mail" is in "Hotmail", and "mai"
    // in "mail".
    assert_eq!(run.app_note("Hotmail"), None);
    assert_eq!(run.app_note("mai"), None);
}

#[test]
fn an_apps_note_is_found_by_the_fold_app_uses() {
    let run = Config::from_toml("[run.app_notes]\n\"Straße\" = \"x\"")
        .expect("a valid config")
        .run;
    assert_eq!(run.app_note("STRASSE"), Some(("Straße", "x")));
}

#[test]
fn a_blank_note_is_no_note() {
    let run = Config::from_toml("[run.app_notes]\nmail = \" \\n \"")
        .expect("a valid config")
        .run;
    assert_eq!(run.app_note("mail"), None);
}

#[test]
fn the_notes_are_held_to_their_lengths() {
    let at = |key: &str, chars: usize| {
        let words = "a".repeat(chars);
        Config::from_toml(&format!("[run]\n{key} = \"{words}\""))
    };
    assert!(at("instructions", 4000).is_ok());
    let error = at("instructions", 4001).expect_err("too long");
    assert_eq!(error.code, ErrorCode::InvalidConfig);
    assert_eq!(
        error.message,
        "run.instructions holds 4001 characters, more than the 4000 it may"
    );
    // Characters, not bytes, are counted.
    assert!(at("instructions", 0).is_ok());
    let arabic = "ح".repeat(4000);
    assert!(Config::from_toml(&format!("[run]\ninstructions = \"{arabic}\"")).is_ok());
    assert!(at("app_notes.mail", 2000).is_ok());
    let error = at("app_notes.mail", 2001).expect_err("too long");
    assert_eq!(error.code, ErrorCode::InvalidConfig);
    assert_eq!(
        error.message,
        "run.app_notes `mail` holds 2001 characters, more than the 2000 a note may"
    );
}

#[test]
fn a_note_names_one_app() {
    for (text, message) in [
        (
            "[run.app_notes]\n\"\" = \"x\"",
            "run.app_notes `` names no app",
        ),
        (
            "[run.app_notes]\n\" \" = \"x\"",
            "run.app_notes ` ` names no app",
        ),
        (
            "[run.app_notes]\nMail = \"x\"\nmail = \"y\"",
            "run.app_notes `mail` and `Mail` name the same app, as case is folded",
        ),
    ] {
        let error = Config::from_toml(text).expect_err(text);
        assert_eq!(error.code, ErrorCode::InvalidConfig);
        assert_eq!(error.message, message);
    }
    let error = Config::from_toml("[run]\napp_note = {}").expect_err("no such key");
    assert_eq!(error.code, ErrorCode::InvalidConfig);
    let error = Config::from_toml("[run]\napp_notes = { mail = 3 }").expect_err("not text");
    assert_eq!(error.code, ErrorCode::InvalidConfig);
}
