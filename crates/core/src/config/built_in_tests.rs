//! The fixed risk words and shortcuts count whatever a config file lists,
//! the default ones until a file sets their list, and what a file lists
//! counts beside the fixed ones.

use super::Config;
use crate::actions::parse_line;
use crate::perception::{Capabilities, Element, Role, State};
use crate::safety::{Decision, check};

/// A button called `name`.
pub(super) fn named(name: &str, password: bool) -> Element {
    Element {
        id: 1,
        depth: 0,
        role: Role::Button,
        name: name.to_owned(),
        value: None,
        state: State {
            password,
            ..State::default()
        },
        bounds: None,
        capabilities: Capabilities::default(),
    }
}

/// Whether the gate of the config `file` asks about `line` on a button
/// called `name`.
fn asks(file: &str, line: &str, name: &str) -> bool {
    let rules = Config::from_toml(file)
        .expect("a valid config")
        .risk_rules();
    let button = named(name, false);
    let decision = check(
        &parse_line(line).unwrap(),
        Some(&button),
        None,
        &rules.unwrap(),
    );
    matches!(decision, Decision::Confirm(_))
}

/// A file that sets both lists to nothing, and one whose lists name what
/// no screen and no keyboard has.
const FILES: [&str; 2] = [
    "[safety]\nrisk_words = []\nrisk_keys = []",
    "[safety]\nrisk_words = [\"zzzxqy\"]\nrisk_keys = [\"ctrl+f11\"]",
];

#[test]
fn every_fixed_word_counts_whatever_a_file_lists() {
    // Sending, paying and deleting, as Safety in `AGENTS.md` names them.
    let fixed = [
        "send",
        "post",
        "publish",
        "submit",
        "pay",
        "buy",
        "purchase",
        "checkout",
        "check out",
        "place order",
        "order now",
        "subscribe",
        "transfer",
        "withdraw",
        "delete",
        "remove",
        "erase",
        "discard",
        "empty",
    ];
    for word in fixed {
        for file in ["", FILES[0], FILES[1]] {
            assert!(asks(file, "click #1", word), "{word} with {file:?}");
        }
    }
}

#[test]
fn every_default_word_counts_until_a_file_sets_the_list() {
    let default = [
        "unsubscribe",
        "uninstall",
        "quit",
        "exit",
        "close",
        "sign out",
        "sign off",
        "log out",
        "log off",
        "logout",
        "shut down",
        "restart",
    ];
    for word in default {
        assert!(asks("", "click #1", word), "{word}");
        for file in FILES {
            assert!(!asks(file, "click #1", word), "{word} with {file:?}");
        }
    }
}

#[test]
fn every_fixed_shortcut_counts_whatever_a_file_lists() {
    for keys in ["shift+delete", "ctrl+enter", "meta+enter"] {
        for file in ["", FILES[0], FILES[1]] {
            let line = format!("key {keys}");
            assert!(asks(file, &line, "Notes"), "{keys} with {file:?}");
        }
    }
}

#[test]
fn every_default_shortcut_counts_until_a_file_sets_the_list() {
    let default = [
        "alt+f4",
        "ctrl+f4",
        "ctrl+q",
        "ctrl+shift+q",
        "ctrl+w",
        "ctrl+shift+w",
        "meta+q",
        "meta+shift+q",
        "meta+w",
        "meta+shift+w",
    ];
    for keys in default {
        let line = format!("key {keys}");
        assert!(asks("", &line, "Notes"), "{keys}");
        for file in FILES {
            assert!(!asks(file, &line, "Notes"), "{keys} with {file:?}");
        }
    }
}

#[test]
fn what_a_file_lists_counts_beside_the_fixed_entries() {
    // A word in another script, and a shortcut.
    assert!(asks("[safety]\nrisk_words = [\"حذف\"]", "click #1", "حذف"));
    assert!(asks(FILES[1], "click #1", "zzzxqy"));
    assert!(asks(FILES[1], "key ctrl+f11", "Notes"));
    for file in ["", FILES[0]] {
        assert!(!asks(file, "click #1", "zzzxqy"), "{file:?}");
        assert!(!asks(file, "key ctrl+f11", "Notes"), "{file:?}");
        assert!(!asks(file, "click #1", "Next page"), "{file:?}");
    }
}
