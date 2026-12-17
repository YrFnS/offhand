//! The text form of a snapshot: one short line per element.
//!
//! ```text
//!   #7 field "User"="sam" focused set focus
//! ```
//!
//! One space per level of depth, the id, the role word, the name, `=` and
//! the value, the states that differ from the ordinary case, then the
//! commands the element accepts through accessibility: `click`, `set`,
//! `scroll`, `focus`. An empty name is left out. A caller pays for every
//! character, so nothing else is printed.

use super::element::{Capabilities, Element, State};
use super::view::View;
use crate::text::{escape, is_invisible, is_unprintable, shorten};

impl View<'_> {
    /// One line per element, then one line saying where the cap cut the
    /// list, when it did.
    pub fn to_text(&self) -> String {
        let mut text = String::new();
        for element in &self.elements {
            line(&mut text, element, self.text_chars);
        }
        if let Some(id) = self.cut_after() {
            text.push_str(&format!(
                "cut after #{id}: {} of {} elements\n",
                self.elements.len(),
                self.total
            ));
        }
        text
    }
}

fn line(text: &mut String, element: &Element, max_chars: usize) {
    for _ in 0..element.depth {
        text.push(' ');
    }
    text.push_str(&format!("#{} {}", element.id, element.role.word()));
    if !element.name.is_empty() {
        text.push(' ');
        text.push_str(&quote(&element.name, max_chars));
    }
    if let Some(value) = &element.value {
        text.push_str(if element.name.is_empty() { " =" } else { "=" });
        text.push_str(&quote(value, max_chars));
    }
    for (holds, word) in marks(element.state, element.capabilities) {
        if holds {
            text.push(' ');
            text.push_str(word);
        }
    }
    text.push('\n');
}

/// Every state and command word, each with whether the element prints it.
/// Both structs are taken apart by field, so a new field stops the build
/// here.
fn marks(state: State, capabilities: Capabilities) -> [(bool, &'static str); 12] {
    let State {
        enabled,
        focused,
        password,
        checked,
        expanded,
        selected,
    } = state;
    let Capabilities {
        press,
        focus,
        set_value,
        scroll,
    } = capabilities;
    [
        (!enabled, "disabled"),
        (focused, "focused"),
        (password, "password"),
        (checked == Some(true), "checked"),
        (checked == Some(false), "unchecked"),
        (expanded == Some(true), "expanded"),
        (expanded == Some(false), "collapsed"),
        (selected == Some(true), "selected"),
        // A disabled element accepts no command.
        (enabled && press, "click"),
        (enabled && set_value, "set"),
        (enabled && scroll, "scroll"),
        (enabled && focus, "focus"),
    ]
}

/// `text` cut to `max_chars` and put in quotes, with every character that
/// could end the quote, end the line or hide written as an escape the
/// command lexer reads.
fn quote(text: &str, max_chars: usize) -> String {
    let mut quoted = String::from('"');
    for c in shorten(text, max_chars).chars() {
        match c {
            '"' => quoted.push_str("\\\""),
            '\\' => quoted.push_str("\\\\"),
            '\n' => quoted.push_str("\\n"),
            '\r' => quoted.push_str("\\r"),
            '\t' => quoted.push_str("\\t"),
            // The Unicode line and paragraph separators break a line too.
            '\u{2028}' | '\u{2029}' => quoted.push_str(&escape(c)),
            other if is_unprintable(other) || is_invisible(other) => {
                quoted.push_str(&escape(other));
            }
            other => quoted.push(other),
        }
    }
    quoted.push('"');
    quoted
}
