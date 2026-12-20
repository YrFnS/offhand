//! A model that reads its replies from a text a person wrote, for demos
//! and tests. It looks at nothing it is shown.
//!
//! ```text
//! open "Character Map"
//! wait 1500
//! ---
//! Now the Select button.
//! click #5
//! ---
//! done "a character is selected"
//! ```
//!
//! A line that holds `---` and nothing else ends a reply. What is between
//! two of them is one reply, given to the loop as a model's would be, so
//! it may hold whatever a model's may: a sentence, a code fence, a line
//! the grammar does not take. A reply may be empty. The text after the
//! last `---` is the last reply, unless it is blank.

use std::collections::VecDeque;

use super::model::{Model, ModelError, Turn};

/// The replies of one script that are still to come, oldest first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scripted {
    replies: VecDeque<String>,
    /// How many the script held.
    held: usize,
}

impl Scripted {
    /// The model that gives the replies of `script`, one for each turn.
    pub fn from_text(script: &str) -> Self {
        // Windows tools often put a byte-order mark in front of a file.
        let lines: Vec<&str> = script.trim_start_matches('\u{feff}').lines().collect();
        let mut replies: VecDeque<String> = lines
            .split(|line| line.trim() == "---")
            .map(|reply| reply.join("\n"))
            .collect();
        if replies.back().is_some_and(|last| last.trim().is_empty()) {
            replies.pop_back();
        }
        Self {
            held: replies.len(),
            replies,
        }
    }
}

impl Model for Scripted {
    fn reply(&mut self, _: &Turn<'_>, _: &mut dyn FnMut() -> bool) -> Result<String, ModelError> {
        self.replies.pop_front().ok_or_else(|| {
            let held = match self.held {
                1 => "1 reply".to_owned(),
                held => format!("{held} replies"),
            };
            ModelError::Final(format!(
                "the script ran out: it held {held}, and the task was not ended by then"
            ))
        })
    }
}
