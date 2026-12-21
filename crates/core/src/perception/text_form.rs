//! The text form of a snapshot: one short line per element.
//!
//! ```text
//!   #7 field "User"="sam" focused set focus
//! ```
//!
//! One space per level of depth, the id, the role word, the name, `=` and
//! the value, the states that differ from the ordinary case, then the
//! commands the element accepts through accessibility: `click`, `set`,
//! `scroll`, `focus`, `toggle` (and with it `check` and `uncheck`), `expand`
//! (and with it `collapse`), `select`. An empty name is left out. A caller pays for every
//! character, so nothing else is printed, but one line before each part of
//! a snapshot that holds what windows its window owns (see `owned`).

use super::element::{Capabilities, Element, State};
use super::view::View;
use crate::text::quote;

impl View<'_> {
    /// One line per element, then one line saying where the cap cut the
    /// list, when it did.
    pub fn to_text(&self) -> String {
        let (mut text, mut part) = (String::new(), None);
        for element in &self.elements {
            if let Some(heading) = self.heading(element.id, &mut part) {
                text.push_str(heading);
                text.push('\n');
            }
            line(
                &mut text,
                element,
                self.name_chars(element),
                self.text_chars,
            );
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

fn line(text: &mut String, element: &Element, name_chars: usize, value_chars: usize) {
    for _ in 0..element.depth {
        text.push(' ');
    }
    text.push_str(&format!("#{} {}", element.id, element.role.word()));
    if !element.name.is_empty() {
        text.push(' ');
        text.push_str(&quote(&element.name, name_chars));
    }
    if let Some(value) = &element.value {
        text.push_str(if element.name.is_empty() { " =" } else { "=" });
        text.push_str(&quote(value, value_chars));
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
fn marks(state: State, capabilities: Capabilities) -> [(bool, &'static str); 15] {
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
        toggle,
        expand,
        select,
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
        (enabled && toggle, "toggle"),
        (enabled && expand, "expand"),
        (enabled && select, "select"),
    ]
}
