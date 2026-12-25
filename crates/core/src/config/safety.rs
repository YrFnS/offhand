//! `[safety]`: what is asked about, and how the person is asked and stops a
//! session.

use serde::Deserialize;

use super::built_in;
use crate::actions::{Key, KeyCombo};
use crate::error::{Error, ErrorCode};

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Safety {
    /// Words or phrases that make a control risky to press, beside the
    /// fixed ones for sending, paying and deleting, which always count.
    pub risk_words: Vec<String>,
    /// Shortcuts that need approval, beside the fixed ones.
    pub risk_keys: Vec<String>,
    /// Address schemes `open` may use without approval, for an address that
    /// names a host, as `https://example.com` does, or one mailbox after
    /// `mailto:`; any other address is asked about. Each a letter, then one
    /// or more of letters, digits, `+`, `-`, `.`. None asks about all.
    pub open_schemes: Vec<String>,
    /// How long the question to the person at the machine waits for an
    /// answer, in milliseconds, before it counts as a no. At least 1.
    pub confirm_millis: u32,
    /// The most characters that question shows of each text that came from
    /// the caller or the screen: the command, an element's name, the
    /// reason. At least the length of the gate's longest reason: 221, and 2
    /// more for each character a risk word of the file has beyond 11. At most 600.
    pub confirm_chars: usize,
    /// How many minutes the person may let one button that sends be pressed
    /// again unasked, when they say yes to that in a question of its own. The
    /// question names the time. 0 never offers it. At most 480.
    pub send_minutes: u32,
    /// The key the person at the machine presses to stop a session for
    /// good: one key as a `key` line names it, with no modifier. A letter,
    /// a digit, a named key, or `f1` to `f12`.
    pub stop_key: String,
    /// How many presses of `stop_key` stop the session. At least 1, at most
    /// 5.
    pub stop_presses: u8,
    /// The longest time from the first of those presses to the last, in
    /// milliseconds. At least 1, and 200 for each press after the first.
    pub stop_millis: u32,
    /// How long after offhand itself posts `stop_key`, in drive mode, a
    /// press of that key still counts as offhand's own and not the
    /// person's, in milliseconds. At least 1, at most 1000.
    pub stop_settle_millis: u32,
    /// How long drive mode sleeps after each event of `stop_key` that
    /// offhand itself posts, in milliseconds, so that the key stays down,
    /// and then up, long enough for the platform's watch to report each of
    /// those presses as one. It must be longer than the time between two
    /// looks of that watch, which is 10 ms on Windows. At least 20, at most
    /// 1000.
    pub stop_pace_millis: u32,
}

impl Safety {
    /// `stop_key` as a key. An error names the setting.
    pub fn watched_key(&self) -> Result<Key, Error> {
        let invalid = |why: &str| {
            Error::new(
                ErrorCode::InvalidConfig,
                format!("safety.stop_key `{}` {why}", self.stop_key),
            )
        };
        let combo = KeyCombo::parse(&self.stop_key)
            .map_err(|error| invalid(&format!("is not a key: {}", error.message)))?;
        if combo.modifiers.is_empty() {
            Ok(combo.key)
        } else {
            Err(invalid("must be one key with no modifier"))
        }
    }
}

impl Default for Safety {
    fn default() -> Self {
        Self {
            risk_words: built_in::default_words(),
            risk_keys: built_in::DEFAULT_KEYS.map(str::to_owned).to_vec(),
            open_schemes: ["http", "https"].map(str::to_owned).to_vec(),
            confirm_millis: 30_000,
            confirm_chars: 300,
            send_minutes: 30,
            stop_key: "esc".to_owned(),
            stop_presses: 2,
            stop_millis: 600,
            stop_settle_millis: 100,
            stop_pace_millis: 30,
        }
    }
}
