//! The values the options take: each read from its text, or `invalid_args`
//! that says what the option needs.

use offhand_core::error::Error;
use offhand_core::perception::Role;
use offhand_core::platform::WindowHandle;

use super::invalid;

/// How many times `bench` measures each step.
pub(super) fn runs(text: &str) -> Result<u32, Error> {
    let count = text.parse().ok().filter(|count| *count > 0);
    count.ok_or_else(|| {
        invalid(format!(
            "--runs needs a count of runs, 1 or more, not `{text}`"
        ))
    })
}

/// A display's number, which counts from 1.
pub(super) fn display(text: &str) -> Result<u32, Error> {
    let number = text.parse().ok().filter(|number| *number > 0);
    number.ok_or_else(|| {
        invalid(format!(
            "--display needs the number of a display, such as 1, not `{text}`"
        ))
    })
}

pub(super) fn handle(text: &str) -> Result<WindowHandle, Error> {
    text.parse().map(WindowHandle).map_err(|_| {
        invalid(format!(
            "--window needs a handle from `offhand windows`, not `{text}`"
        ))
    })
}

/// An element id, written `#7` or `7`.
pub(super) fn element(text: &str) -> Result<u32, Error> {
    text.strip_prefix('#').unwrap_or(text).parse().map_err(|_| {
        invalid(format!(
            "--within needs an element id such as #7, not `{text}`"
        ))
    })
}

/// A place in an element's text, counted in characters from 0.
pub(super) fn place(text: &str) -> Result<usize, Error> {
    text.parse().map_err(|_| {
        invalid(format!(
            "--from needs the number of a character, 0 for the first, not `{text}`"
        ))
    })
}

pub fn role(word: &str) -> Result<Role, Error> {
    Role::parse(word).ok_or_else(|| {
        let words: Vec<&str> = Role::ALL.iter().map(|role| role.word()).collect();
        invalid(format!("unknown role `{word}`; use {}", words.join(", ")))
    })
}
