//! The text form of a snapshot: one short line per element.
//!
//! ```text
//!   #7 field "User"="sam" focused set focus
//! ```
//!
//! One space per ancestor that is printed too, the id, the role word, the name, `=` and
//! the value, the states that differ from the ordinary case, then the
//! commands the element accepts through accessibility: `click`, `set`,
//! `scroll`, `focus`, `toggle` (and with it `check` and `uncheck`), `expand`
//! (and with it `collapse`), `select`. After `scroll` stands how far down
//! the element is scrolled where its app says so, as `scroll 40%`: below 100%
//! it goes on under what is listed. An empty name is left out. A caller
//! pays for every character, so nothing else is printed, but one line
//! before each part of a snapshot that holds what windows its window owns
//! (see `owned`). A table has a line for each row (see `table_form`).

use super::cut::Most;
use super::element::{Capabilities, Element, State};
use super::view::View;
use crate::text::quote;

impl View<'_> {
    /// One line per element, then what `left_out` says and what a search did
    /// not look through (see `unsearched`).
    pub fn to_text(&self) -> String {
        let (mut text, mut part) = (String::new(), None);
        let mut rows = self.rows().into_iter().peekable();
        let mut told = 0;
        for (indent, element) in self.indented() {
            if element.id <= told {
                continue;
            }
            if let Some(heading) = self.heading(element.id, &mut part) {
                text.push_str(heading);
                text.push('\n');
            }
            // A row starts with its own element or, where that says nothing
            // and is not printed, with the first one in it that is.
            while rows.next_if(|(_, last, _)| *last < element.id).is_some() {}
            if let Some((_, last, row)) = rows.next_if(|(first, ..)| *first <= element.id) {
                text.push_str(&" ".repeat(indent));
                text.push_str(&row);
                text.push('\n');
                told = last;
                continue;
            }
            line(&mut text, indent, element, self.most);
        }
        text.push_str(&self.left_out());
        for note in self.unsearched.notes() {
            text.push_str(&note);
            text.push('\n');
        }
        text
    }

    /// The line that says what the cap left out, the one that says that the
    /// window was not read to its end, the one that says that no web page was
    /// there and the one that says that columns were not
    /// read, each only when there is something to say.
    pub(super) fn left_out(&self) -> String {
        let unread = match self.columns_unread() {
            0 => String::new(),
            rows => format!(
                "rows whose columns were not read, as time ran out or the list changed meanwhile, \
                 so that no search by text finds what is in them: {rows}; observe again, scroll, \
                 or read one by within and from 0\n"
            ),
        };
        self.cut_off() + self.too_large() + self.no_page() + &unread
    }

    fn too_large(&self) -> &'static str {
        if self.elements_unread() {
            "the window has more elements than one read takes: the rest are in no snapshot, and no \
             search or name finds them; close or fold what is not needed in it, and observe again\n"
        } else {
            ""
        }
    }

    /// Of a browser whose page never comes, one line too many is less harm
    /// than a page that is taken for an empty one.
    fn no_page(&self) -> &'static str {
        if self.page_unread() {
            "no web page is listed, only the frame of the browser: the page was not there yet when \
             the snapshot had used up its reads; observe again after `act` with `wait 1000`, or \
             raise the settings web.page_reads and web.page_pause_millis\n"
        } else if self.page_withheld() {
            "no web page is listed, only the frame of the browser: one built on Chromium shows its \
             page to other programs only when it was started with \
             --force-renderer-accessibility; have it closed and started again with that, or, when \
             it was, observe again once the page is there\n"
        } else {
            ""
        }
    }

    fn cut_off(&self) -> String {
        let Some(id) = self.cut_after() else {
            return String::new();
        };
        let (shown, total) = (self.elements.len(), self.total);
        match self.outside {
            None => format!("cut after #{id}: {shown} of {total} elements\n"),
            Some(outside) if outside == total - shown => format!(
                "{shown} of {total} elements shown, the rest are outside the visible part: \
                 scroll, or ask by text, role or within\n"
            ),
            Some(_) => format!(
                "cut after #{id}: {shown} of {total} elements, the visible part holds more: \
                 ask by text, role or within\n"
            ),
        }
    }

    /// Each printed element with how many of its ancestors are printed.
    fn indented(&self) -> impl Iterator<Item = (usize, &Element)> {
        let mut printed = self.elements.iter().copied().peekable();
        // The depths of the printed ancestors of the element at hand. A
        // root is at depth 0, so each part of a snapshot starts over.
        let mut above: Vec<u32> = Vec::new();
        self.all.iter().filter_map(move |element| {
            while above.last().is_some_and(|depth| *depth >= element.depth) {
                above.pop();
            }
            let element = printed.next_if(|next| next.id == element.id)?;
            let indent = above.len();
            above.push(element.depth);
            Some((indent, element))
        })
    }
}

impl Element {
    /// The element's line, with at most `chars` characters of its name and
    /// of its value, for a message that lists a few.
    pub(crate) fn printed(&self, chars: usize) -> String {
        let mut text = String::new();
        line(&mut text, 0, self, Most::same(chars));
        text.truncate(text.trim_end().len());
        text
    }
}

/// One element's line, `indent` spaces in, its name and value cut to `most`.
pub(super) fn line(text: &mut String, indent: usize, element: &Element, most: Most) {
    for _ in 0..indent {
        text.push(' ');
    }
    text.push_str(&format!("#{} {}", element.id, element.role.word()));
    if !element.name.is_empty() {
        text.push(' ');
        text.push_str(&quote(&most.name(element), usize::MAX));
    }
    if let Some(value) = most.value(element) {
        text.push_str(if element.name.is_empty() { " =" } else { "=" });
        text.push_str(&quote(&value, usize::MAX));
    }
    text.push_str(&words(element));
    text.push('\n');
}

/// The states and the commands of an element, each after a space.
pub(super) fn words(element: &Element) -> String {
    let mut text = String::new();
    for (holds, word) in marks(element.state, element.capabilities) {
        if holds {
            text.push(' ');
            text.push_str(word);
        }
        if let (true, "scroll", Some(percent)) = (holds, word, element.state.scrolled) {
            text.push_str(&format!(" {percent}%"));
        }
    }
    text
}

/// Every state and command word, each with whether the element prints it.
/// Both structs are taken apart by field, so a new field stops the build
/// here.
fn marks(state: State, capabilities: Capabilities) -> [(bool, &'static str); 18] {
    let State {
        enabled,
        focused,
        password,
        // No word of its own: a line of the snapshot says it (`left_out`).
        page_unread: _,
        page_withheld: _,
        elements_unread: _,
        checked,
        expanded,
        selected,
        // No word of its own: it follows `scroll` (`line`).
        scrolled: _,
        columns_unread,
        rows_unread,
        text_unread,
    } = state;
    let Capabilities {
        press,
        focus,
        set_value,
        // The command that does it is `set` in all three cases.
        chosen: _,
        option_or_text: _,
        typed: _,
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
        (columns_unread, "columns-unread"),
        (rows_unread, "rows-unread"),
        (text_unread, "text-unread"),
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
