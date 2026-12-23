//! A name written to push the reason out of the question does not: the
//! person still reads which risk word stopped the line.

use super::ask::{Asking, question};
use crate::actions::parse_line;
use crate::config::Config;
use crate::perception::{Capabilities, Element, Role, State};
use crate::safety::{Decision, check};

/// The line of the question that says why `line` is asked about, where
/// every element it names is a button called `name`. `ends` is whether
/// the line is a drag, which ends on a second such button.
fn reason_shown(config: &Config, line: &str, name: &str, ends: bool) -> String {
    let button = Element {
        id: 1,
        depth: 0,
        role: Role::Button,
        name: name.to_owned(),
        value: None,
        state: State::default(),
        bounds: None,
        capabilities: Capabilities::default(),
    };
    let end = ends.then_some(&button);
    let command = parse_line(line).unwrap();
    let rules = config.risk_rules().unwrap();
    let Decision::Confirm(reason) = check(&command, Some(&button), end, &rules) else {
        panic!("{line} on {name:?} should be asked about");
    };
    let asking = Asking::from_settings(&config.safety);
    let words = question(&command, Some(&button), end, &reason, &rules, asking);
    let shown = words.lines().last().unwrap();
    assert!(shown.starts_with("Reason: "), "{shown}");
    shown.to_owned()
}

#[test]
fn a_name_of_hidden_characters_leaves_the_risk_word_in_the_question() {
    let matches = "matches the risk word `send`";
    let floor = Config::from_toml("[safety]\nconfirm_chars = 221").unwrap();
    // A zero width space, a soft hyphen, a variation selector and a tag
    // letter take no space; the other two could rewrite the line; a
    // letter is shown as it is.
    let pads = [
        '\u{200b}',
        '\u{ad}',
        '\u{fe0f}',
        '\u{e0041}',
        '\u{202e}',
        '\u{7}',
        'x',
    ];
    for config in [Config::default(), floor] {
        let chars = config.safety.confirm_chars;
        for pad in pads {
            for count in [50, 200] {
                let name = format!("{} send", String::from(pad).repeat(count));
                let what = format!("{count} of {:x} at {chars}", u32::from(pad));
                let click = reason_shown(&config, "click #1", &name, false);
                assert!(click.ends_with(matches), "{what}: {click}");
                let drag = reason_shown(&config, "drag #1 #2", &name, true);
                assert_eq!(drag.matches(matches).count(), 2, "{what}: {drag}");
            }
        }
    }
}
