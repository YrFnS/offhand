//! The built-in risk words and shortcuts count whatever a config file
//! lists, and what it lists counts beside them.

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

#[test]
fn no_list_of_risk_words_takes_a_built_in_word_away() {
    // No list, an empty one, one whose entries hold no word, one that
    // matches nothing on any screen, and one in another script.
    for list in ["", "risk_words = []", "risk_words = [\" \", \"?!\"]"] {
        assert!(
            asks(&format!("[safety]\n{list}"), "click #1", "Send payment"),
            "{list}"
        );
    }
    for word in ["zzzxqy", "حذف"] {
        let file = format!("[safety]\nrisk_words = [\"{word}\"]");
        assert!(asks(&file, "click #1", "Send payment"), "{word}");
        assert!(asks(&file, "click #1", "Delete account"), "{word}");
        // And the word it adds counts too.
        assert!(asks(&file, "click #1", word), "{word}");
        assert!(!asks("", "click #1", word), "{word} is not built in");
    }
    assert!(!asks("", "click #1", "Next page"));
}

#[test]
fn no_list_of_risk_keys_takes_a_built_in_shortcut_away() {
    for list in [
        "",
        "risk_keys = []",
        "risk_keys = [\"a\"]",
        "risk_keys = [\"ctrl+s\"]",
    ] {
        let file = format!("[safety]\n{list}");
        assert!(asks(&file, "key alt+f4", "Notes"), "{list}");
        assert!(asks(&file, "key ctrl+enter", "Notes"), "{list}");
    }
    assert!(asks(
        "[safety]\nrisk_keys = [\"ctrl+s\"]",
        "key ctrl+s",
        "Notes"
    ));
    assert!(!asks("", "key ctrl+s", "Notes"));
}

#[test]
fn the_default_config_lists_no_word_and_no_shortcut_of_its_own() {
    let safety = Config::default().safety;
    assert!(safety.risk_words.is_empty() && safety.risk_keys.is_empty());
}
