//! Decides whether one command may run without asking a person.

use super::rules::RiskRules;
use crate::actions::{Command, Key, KeyPress, NamedKey};
use crate::perception::Element;
use crate::text::{printable, shorten};

/// The most characters of a control's label a reason repeats.
const LABEL_CHARS: usize = 60;

/// What the gate says about one command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    Allow,
    /// A person at the machine must approve; the text says why.
    Confirm(String),
}

/// Judges `command`. `element` is the element the command acts on (its
/// target, or the focused element for `type` and `key`) when that is known.
pub fn check(command: &Command, element: Option<&Element>, rules: &RiskRules) -> Decision {
    let reason = match command {
        Command::Confirm { question } => Some(printable(question)),
        // A drag presses the button where it starts, as a click does.
        Command::Click { .. } | Command::Drag { .. } => {
            element.and_then(|element| risky_label(element, rules))
        }
        Command::Type { text } => element.and_then(|element| risky_typing(text, element, rules)),
        Command::Set { .. } => element.and_then(password_field),
        Command::Key { presses } => risky_keys(presses, element, rules),
        Command::Open { what } => (!rules.opens_freely(what)).then(|| {
            format!(
                "opens `{}`, which is neither an allowed address nor an app name",
                printable(what)
            )
        }),
        Command::Move { .. }
        | Command::Scroll { .. }
        | Command::Focus { .. }
        | Command::Wait { .. } => None,
    };
    reason.map_or(Decision::Allow, Decision::Confirm)
}

fn risky_label(element: &Element, rules: &RiskRules) -> Option<String> {
    rules.risky_word(&element.name).map(|word| {
        format!(
            "\"{}\" matches the risk word `{word}`",
            printable(&shorten(&element.name, LABEL_CHARS))
        )
    })
}

fn password_field(element: &Element) -> Option<String> {
    element
        .state
        .password
        .then(|| "types into a password field".to_owned())
}

/// Typed text presses the focused control when it holds a space or a new
/// line, exactly as the Space and Enter keys do.
fn risky_typing(text: &str, focused: &Element, rules: &RiskRules) -> Option<String> {
    password_field(focused).or_else(|| {
        text.contains(char::is_whitespace)
            .then(|| risky_label(focused, rules))
            .flatten()
    })
}

fn risky_keys(
    presses: &[KeyPress],
    focused: Option<&Element>,
    rules: &RiskRules,
) -> Option<String> {
    presses.iter().find_map(|press| {
        if rules.risky_key(&press.combo) {
            return Some(format!("`{}` is a risk shortcut", press.combo));
        }
        let activates = press.combo.modifiers.is_empty()
            && matches!(
                press.combo.key,
                Key::Named(NamedKey::Enter | NamedKey::Space)
            );
        if activates {
            return focused.and_then(|element| risky_label(element, rules));
        }
        None
    })
}
