//! The texts of a window that never hold still: a clock, a progress bar, the
//! time a song has played. A window that shows one reads otherwise at each
//! look, so two readings alone would never agree with a `done` of it.
//!
//! What is let through is narrow. Two readings differ in texts alone when
//! they hold the same lines but for what stands between quotation marks:
//! no element came or went, and none changed its role, its state or its
//! commands. The first time a text differs after a `done`, that `done` is
//! not taken: the model is shown the new reading and told which elements
//! changed. A `done` is taken only when it follows such a one with no other
//! reply between, and nothing changed since but the texts the model was
//! told of, `run.changing_texts` of them at the most. So the model has seen
//! each text change, and has said `done` again of a window that shows it.

use std::collections::BTreeSet;

use super::look::Look;
use super::step::Check;

/// What the looks after the `done` lines of one unbroken row of them found.
#[derive(Debug, Default)]
pub(super) struct Changing {
    /// The numbers of the elements whose texts changed and nothing else
    /// did, as their lines print them. They name the same elements for as
    /// long as nothing but texts changes.
    seen: BTreeSet<String>,
}

impl Changing {
    /// Forgets what changed: another reply came between, or the window
    /// changed in more than its texts.
    pub fn forget(&mut self) {
        self.seen.clear();
    }

    /// What `now`, the look after a `done`, finds of `said`, the look the
    /// model said it of, when at most `most` texts may keep changing.
    pub fn check(&mut self, said: Option<&Look>, now: &Look, most: usize) -> Check {
        let (said, now) = match (said, now) {
            (Some(Look::Read(said)), Look::Read(now)) => (said, now),
            (Some(Look::Read(_)), Look::Failed(_))
            | (Some(Look::Failed(_)) | None, Look::Read(_) | Look::Failed(_)) => {
                self.forget();
                return Check::Unread;
            }
        };
        if said == now {
            return Check::Same;
        }
        let Some(texts) = texts_changed(said, now) else {
            self.forget();
            return Check::Changed;
        };
        let told = texts.is_subset(&self.seen);
        self.seen.extend(texts);
        if told && self.seen.len() <= most {
            Check::Ticking
        } else {
            Check::Changed
        }
    }

    /// The numbers of the elements whose texts changed, as in `#5, #7`,
    /// where a `done` said again may be taken. None where more than texts
    /// changed, or more of them than `most`.
    pub fn told(&self, most: usize) -> Option<String> {
        let few = !self.seen.is_empty() && self.seen.len() <= most;
        few.then(|| self.seen.iter().cloned().collect::<Vec<_>>().join(", "))
    }
}

/// The numbers of the elements whose lines differ between `was` and `now`,
/// when they differ between quotation marks alone. None when the two differ
/// in anything else.
fn texts_changed(was: &str, now: &str) -> Option<BTreeSet<String>> {
    let (mut was, mut now) = (was.lines(), now.lines());
    let mut texts = BTreeSet::new();
    loop {
        match (was.next(), now.next()) {
            (None, None) => return Some(texts),
            (Some(was), Some(now)) if was == now => {}
            (Some(was), Some(now)) if frame(was) == frame(now) => {
                // A line that holds a text starts with its element's number.
                let number = now.split_whitespace().next()?;
                texts.insert(number.strip_prefix('#').map(|_| number.to_owned())?);
            }
            (Some(_), Some(_) | None) | (None, Some(_)) => return None,
        }
    }
}

/// `line` without what stands between quotation marks. A mark or a
/// backslash of the screen's own stands behind a backslash there (see
/// `text::quote`), so no text of the screen ends the quotation.
fn frame(line: &str) -> String {
    let (mut kept, mut quoted) = (String::new(), false);
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                quoted = !quoted;
                kept.push(c);
            }
            '\\' if quoted => _ = chars.next(),
            _ if quoted => {}
            _ => kept.push(c),
        }
    }
    kept
}
