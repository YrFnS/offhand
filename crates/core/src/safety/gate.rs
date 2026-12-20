//! Decides whether one command may run without asking a person.

use super::rules::RiskRules;
use crate::actions::{Command, Key, KeyPress, NamedKey, Target};
use crate::perception::Element;
use crate::text::{printable, visible};

/// The most characters of a control's label a reason repeats.
const LABEL_CHARS: usize = 60;

/// What the gate says about one command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    Allow,
    /// A person at the machine must approve; the text says why.
    Confirm(String),
}

/// Judges `command`. `element` is the element the command acts on: its
/// target, which for a drag is where it starts and for a point is the
/// element at that point, or the focused element for `type` and `key`.
/// `end` is the element a drag ends on. Each is None when it is not known.
/// A drag is judged at both ends, whatever the first one says, and a
/// reason to ask about it says what is at each.
pub fn check(
    command: &Command,
    element: Option<&Element>,
    end: Option<&Element>,
    rules: &RiskRules,
) -> Decision {
    let reason = match command {
        Command::Confirm { question } => Some(printable(question)),
        Command::Click { target, .. } => press(*target, element, rules),
        Command::Drag { from, to } => drag((*from, element), (*to, end), rules),
        Command::Type { text } => element.and_then(|element| risky_typing(text, element, rules)),
        Command::Set { .. } => element.and_then(password_field),
        // What these do to the element, a press on it does as well.
        Command::State { element: id, .. } => press(Target::Element(*id), element, rules),
        Command::Key { presses } => risky_keys(presses, element, rules),
        Command::Open { what } => (!rules.opens_freely(what)).then(|| {
            format!(
                "opens `{}`, which is neither an allowed address nor an app name",
                printable(what)
            )
        }),
        // A `window` line sends, deletes, pays and closes nothing, changes
        // nothing the window holds, and another of them undoes it.
        Command::Move { .. }
        | Command::Scroll { .. }
        | Command::Focus { .. }
        | Command::Window { .. }
        | Command::Wait { .. } => None,
    };
    reason.map_or(Decision::Allow, Decision::Confirm)
}

/// Why a press of a mouse button on `target` is asked about, where
/// `element` is what the screen has there.
fn press(target: Target, element: Option<&Element>, rules: &RiskRules) -> Option<String> {
    match (element, target) {
        (Some(element), Target::Element(_) | Target::Point { .. }) => risky_label(element, rules),
        // No screen was read, which only a dry run on the command line
        // does: a session reads every element a line names.
        (None, Target::Element(_)) => None,
        // A point may be the middle of a button named with a risk word.
        (None, Target::Point { x, y }) => Some(format!(
            "nothing says what is at the point {x},{y}, so a press there cannot be judged"
        )),
    }
}

/// Why a drag is asked about. It presses the button where it starts, as a
/// click does, and lets it go where it ends: what is dropped there lands
/// on that element. So each end is judged, and when either needs a yes the
/// reason names both, the one that needs none too: the person approves the
/// whole drag, and must be told where it lets go. An end that is a
/// numbered element no screen was read for is left out.
fn drag(
    start: (Target, Option<&Element>),
    end: (Target, Option<&Element>),
    rules: &RiskRules,
) -> Option<String> {
    let (starts, ends) = (press(start.0, start.1, rules), press(end.0, end.1, rules));
    if starts.is_none() && ends.is_none() {
        return None;
    }
    let harmless = |element: &Element| format!("{} matches no risk word", label(element));
    let starts = starts.or_else(|| start.1.map(harmless));
    let ends = ends.or_else(|| end.1.map(harmless));
    let ends = ends.map(|ends| format!("where the drag ends, {ends}"));
    let both: Vec<String> = starts.into_iter().chain(ends).collect();
    Some(both.join("; "))
}

/// An element's name as a reason repeats it: in quotes, each character as
/// the question to the person writes it, an escape for one that could
/// rewrite the line or hide in it, and `LABEL_CHARS` characters of that at
/// most, with a mark where it was cut and never inside an escape. So a
/// reason is no longer, in the question too, for a name written to make it
/// long and push the risk word out of view.
fn label(element: &Element) -> String {
    let mut shown = String::from('"');
    let mut left = LABEL_CHARS;
    for c in element.name.chars() {
        let piece = visible(c.encode_utf8(&mut [0; 4]));
        let Some(rest) = left.checked_sub(piece.chars().count()) else {
            shown.push('…');
            break;
        };
        left = rest;
        shown.push_str(&piece);
    }
    shown.push('"');
    shown
}

fn risky_label(element: &Element, rules: &RiskRules) -> Option<String> {
    let risky = rules.risky_word(&element.name);
    risky.map(|word| format!("{} matches the risk word `{word}`", label(element)))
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

/// True when the key makes a character, alone or with Shift only: what
/// `type` would put into the focused field.
pub fn types_character(press: &KeyPress) -> bool {
    let held = press.combo.modifiers;
    !(held.ctrl || held.alt || held.meta)
        && matches!(press.combo.key, Key::Char(_) | Key::Named(NamedKey::Space))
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
        if let Some(reason) = focused
            .filter(|_| types_character(press))
            .and_then(password_field)
        {
            return Some(reason);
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
