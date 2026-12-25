//! The `[run]` settings are a contract: their names, defaults and bounds.

use std::collections::BTreeMap;

use offhand_core::config::{Config, Run};
use offhand_core::error::ErrorCode;

#[test]
fn the_defaults_bound_a_task_and_the_golden_file_names_each() {
    let config = Config::from_toml("").expect("an empty config is valid");
    let run = Run {
        max_steps: 30,
        max_millis: 1_800_000,
        max_questions: 20,
        no_progress_turns: 3,
        ask_again: 2,
        retries: 2,
        retry_millis: 1000,
        changing_texts: 3,
        remembers: 10,
        plain_commands: true,
        lines_as_they_arrive: false,
        history: false,
        history_file: "history.jsonl".into(),
        instructions: String::new(),
        app_notes: BTreeMap::new(),
    };
    assert_eq!(config.run, run);
    let golden = include_str!("golden/defaults.toml");
    let golden: toml::Table = golden.parse().expect("the golden defaults are TOML");
    let named = golden.get("run").and_then(toml::Value::as_table);
    assert_eq!(named.map(toml::Table::len), Some(15));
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
        ("max_millis", 1, 86_400_000),
        ("max_questions", 0, 500),
        ("no_progress_turns", 1, 100),
        ("ask_again", 0, 10),
        ("retries", 0, 10),
        ("retry_millis", 1, 60_000),
        ("changing_texts", 0, 20),
        ("remembers", 1, 100),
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
        "run.instructions holds 4001 characters as the model is sent it, more than the 4000 it may"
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
        "run.app_notes `mail` holds 2001 characters as the model is sent it, more than the 2000 \
         a note may"
    );
}

/// The message of the config whose `[run]` table sets `key` to `words`,
/// or none when it loads.
fn refused(key: &str, words: &str) -> Option<String> {
    let loaded = Config::from_toml(&format!("[run]\n{key} = \"{words}\""));
    loaded.err().map(|error| {
        assert_eq!(error.code, ErrorCode::InvalidConfig);
        error.message
    })
}

#[test]
fn a_note_is_counted_in_characters_not_bytes() {
    assert_eq!(refused("app_notes.mail", &"ح".repeat(2000)), None);
    let message = refused("app_notes.mail", &"ح".repeat(2001)).expect("too long");
    assert!(
        message.contains("`mail` holds 2001 characters"),
        "{message}"
    );
}

#[test]
fn a_text_is_counted_as_the_model_is_sent_it() {
    // U+202E is sent as `\u{202e}`, eight characters: 500 of them are the
    // 4000 the instructions may hold, and 250 the 2000 of a note.
    let hidden = |count: usize| "\u{202e}".repeat(count);
    assert_eq!(refused("instructions", &hidden(500)), None);
    assert!(refused("instructions", &hidden(501)).is_some());
    assert_eq!(
        refused("instructions", &hidden(4000)).as_deref(),
        Some(
            "run.instructions holds 32000 characters as the model is sent it, more than the \
             4000 it may"
        )
    );
    assert_eq!(refused("app_notes.mail", &hidden(250)), None);
    let message = refused("app_notes.mail", &hidden(251)).expect("too long");
    assert!(message.contains("holds 2008 characters"), "{message}");
    // Each line after the first is sent with its line break and two spaces
    // of indent: 1000 lines of one letter are 1000 + 999 * 3 characters.
    let lines = |count: usize| vec!["a"; count].join("\\n");
    assert_eq!(refused("instructions", &lines(1000)), None);
    let message = refused("instructions", &lines(1001)).expect("too long");
    assert!(message.contains("holds 4001 characters"), "{message}");
    // Blank lines before the text and anything blank after it are not sent.
    let padded = format!("\\n\\n{}\\n \\n", "a".repeat(4000));
    assert_eq!(refused("instructions", &padded), None);
}

#[test]
fn a_key_is_held_to_its_length_as_the_model_is_sent_it() {
    let keyed = |key: &str| refused(&format!("app_notes.\"{key}\""), "x");
    assert_eq!(keyed(&"a".repeat(200)), None);
    let long = keyed(&"a".repeat(201)).expect("too long");
    assert_eq!(
        long,
        format!(
            "run.app_notes `{}…` is a name of 201 characters as the model is sent it, more than \
             the 200 it may hold",
            "a".repeat(200)
        )
    );
    // 24 of U+202E are 192 characters as their escapes.
    let hidden = |count: usize| format!("mail-app{}", "\u{202e}".repeat(count));
    assert_eq!(keyed(&hidden(24)), None);
    let message = keyed(&hidden(25)).expect("too long");
    assert!(message.contains("is a name of 208 characters"), "{message}");
    assert!(!message.contains('\u{202e}'), "{message}");
}

#[test]
fn a_key_that_could_break_a_line_is_escaped_in_each_error() {
    // A newline, U+202E and a zero width space in the key, written as TOML
    // escapes.
    let long = format!(
        "[run.app_notes]\n\"ma\\nil\\u202E\\u200B\" = \"{}\"",
        "a".repeat(2001)
    );
    let twice =
        "[run.app_notes]\n\"Ma\\nil\\u202E\\u200B\" = \"x\"\n\"ma\\nil\\u202E\\u200B\" = \"y\"";
    for (text, message) in [
        (
            long.as_str(),
            "run.app_notes `ma\\u{a}il\\u{202e}\\u{200b}` holds 2001 characters as the model is \
             sent it, more than the 2000 a note may",
        ),
        (
            twice,
            "run.app_notes `ma\\u{a}il\\u{202e}\\u{200b}` and `Ma\\u{a}il\\u{202e}\\u{200b}` name \
             the same app, as case is folded",
        ),
    ] {
        let error = Config::from_toml(text).expect_err(message);
        assert_eq!(error.code, ErrorCode::InvalidConfig);
        assert_eq!(error.message, message);
    }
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
        // A key of characters that take no space names none either.
        (
            "[run.app_notes]\n\"\\u200B \\uFEFF\" = \"x\"",
            "run.app_notes `\\u{200b} \\u{feff}` names no app",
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
    // A blank key is not printed whole, however long it is.
    let blank = format!("[run.app_notes]\n\"{}\" = \"x\"", " ".repeat(5000));
    let error = Config::from_toml(&blank).expect_err("a blank key");
    assert_eq!(
        error.message,
        format!("run.app_notes `{}…` names no app", " ".repeat(200))
    );
    let error = Config::from_toml("[run]\napp_note = {}").expect_err("no such key");
    assert_eq!(error.code, ErrorCode::InvalidConfig);
    let error = Config::from_toml("[run]\napp_notes = { mail = 3 }").expect_err("not text");
    assert_eq!(error.code, ErrorCode::InvalidConfig);
}

#[test]
fn a_history_with_an_empty_file_name_is_refused_by_name() {
    let error = Config::from_toml("[run]\nhistory_file = ''").expect_err("no file is named");
    assert_eq!(error.message, "run.history_file must name a file");
}
