//! The `[marks]` settings.

use serde::Deserialize;

use super::Corner;
use crate::error::{Error, ErrorCode};

/// The most `before_millis` may be: each line that acts waits as long.
const BEFORE_MILLIS_MOST: u32 = 5000;

/// The most shapes and texts an agent may have on the screen at once, the
/// most characters of one text, which is one line, and the longest that what
/// an agent draws while it works may stay, in seconds.
const SHAPES_MOST: u32 = 200;
const TEXT_CHARS_MOST: u32 = 240;
const STAY_SECONDS_MOST: u32 = 600;

/// What offhand draws over the person's desktop while a session works there,
/// and what an agent may draw there with the lines of `session::guide`.
/// Every click goes through it to what is under it, and no picture that
/// offhand takes holds it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Marks {
    /// Whether the element that a line is about to act on gets a frame, where
    /// it shows.
    pub next_action: bool,
    /// How long the frame stands before the line runs, in milliseconds. At
    /// most `BEFORE_MILLIS_MOST`.
    pub before_millis: u32,
    /// Whether a bar says what the session does now, and which key stops it.
    pub state: bool,
    /// The corner of the person's main display the bar is in.
    pub corner: Corner,
    /// The most shapes and texts of an agent there are at once.
    pub shapes_most: u32,
    /// The most characters of the text of a shape and of `say`.
    pub text_chars: u32,
    /// How long what an agent draws stays after its last line that drew, in
    /// the modes that act, in seconds. Guide mode keeps it until `clear`.
    pub stay_seconds: u32,
    /// The corner of the person's main display the text of `say` is in:
    /// another than `corner`, where the bar is.
    pub say_corner: Corner,
}

impl Default for Marks {
    fn default() -> Self {
        Self {
            next_action: false,
            before_millis: 400,
            state: false,
            corner: Corner::TopRight,
            shapes_most: 50,
            text_chars: 120,
            stay_seconds: 30,
            say_corner: Corner::BottomLeft,
        }
    }
}

impl Marks {
    pub(super) fn check(&self) -> Result<(), Error> {
        let invalid = |why: String| Err(Error::new(ErrorCode::InvalidConfig, why));
        if self.before_millis > BEFORE_MILLIS_MOST {
            return invalid(format!(
                "marks.before_millis must be at most {BEFORE_MILLIS_MOST}"
            ));
        }
        for (name, value, most) in [
            ("shapes_most", self.shapes_most, SHAPES_MOST),
            ("text_chars", self.text_chars, TEXT_CHARS_MOST),
            ("stay_seconds", self.stay_seconds, STAY_SECONDS_MOST),
        ] {
            if !(1..=most).contains(&value) {
                return invalid(format!("marks.{name} must be from 1 to {most}"));
            }
        }
        if self.say_corner == self.corner {
            return invalid(
                "marks.say_corner must be another corner than marks.corner, where the bar is"
                    .to_owned(),
            );
        }
        Ok(())
    }
}
