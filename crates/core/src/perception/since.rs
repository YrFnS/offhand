//! What a caller is shown of a window after its lines: all of it when that
//! is short, and otherwise what it was not shown before, when that is.
//!
//! Elements have no name that outlives a snapshot, so the two lists are
//! compared by what they print: an element whose line reads as one of the
//! list before it is not new, whatever its number is now.

use std::collections::{HashMap, VecDeque};

use super::element::Element;
use super::text_form::line;
use super::view::View;

/// The text of `now`: whole when it holds at most `chars` characters, and
/// otherwise the lines that the list `before`, of snapshot `number`, does
/// not have. When those are more than `chars` too, as after another page
/// came, or there is no list before it, it is the whole list all the same:
/// a caller that is shown a part would only ask for the rest.
pub fn after(now: &View<'_>, before: Option<(u64, &View<'_>)>, chars: usize) -> String {
    let whole = now.to_text();
    let fits = |text: &str| text.chars().count() <= chars;
    if fits(&whole) {
        return whole;
    }
    let new = before.map(|(number, before)| since(now, number, before));
    new.filter(|new| fits(new)).unwrap_or(whole)
}

/// The lines of `now` that `before`, of snapshot `number`, does not have,
/// under one that says so, then what the cap left out of `now`.
fn since(now: &View<'_>, number: u64, before: &View<'_>) -> String {
    let mut listed: HashMap<String, VecDeque<u32>> = HashMap::new();
    for element in before.elements() {
        listed
            .entry(printed(before, element))
            .or_default()
            .push_back(element.id);
    }
    let (mut new, mut count, mut moved, mut part) = (String::new(), 0, false, None);
    for element in now.elements() {
        match (listed.get_mut(&printed(now, element))).and_then(VecDeque::pop_front) {
            Some(id) => moved |= id != element.id,
            None => {
                // Which of the windows it is in: a dialog that just opened
                // is what a caller has to see.
                if let Some(heading) = now.heading(element.id, &mut part) {
                    new.push_str(heading);
                    new.push('\n');
                }
                count += 1;
                let (name, value) = (now.name_chars(element), now.text_chars);
                line(&mut new, 0, element, name, value);
            }
        }
    }
    let gone: usize = listed.values().map(VecDeque::len).sum();
    let numbers = if moved {
        "under new numbers: observe with `text`, `role` or `within` to reach one of them"
    } else {
        "under the same numbers"
    };
    format!(
        "{count} of {} elements are new or read otherwise than in snapshot {number}, and {gone} of \
         that one are no longer listed; the rest read as there, {numbers}\n{new}{}",
        now.elements().len(),
        now.left_out()
    )
}

/// The line of `element` in `view` without its number, which a change
/// elsewhere in the window moves.
fn printed(view: &View<'_>, element: &Element) -> String {
    let mut text = String::new();
    let unnumbered = Element {
        id: 0,
        ..element.clone()
    };
    line(
        &mut text,
        0,
        &unnumbered,
        view.name_chars(element),
        view.text_chars,
    );
    text
}
