//! The `[run]` settings.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::error::{Error, ErrorCode};
use crate::text::printable;

/// The most `max_steps` may be. A step is one reply of the model, which
/// the person pays for, so the bound keeps a typo from asking for a run
/// with no end in sight.
const MAX_STEPS_MOST: usize = 1000;

/// The most `no_progress_turns` may be: more turns that do nothing than
/// this are a run that is stuck, whatever the task.
const NO_PROGRESS_TURNS_MOST: usize = 100;

/// The most `ask_again` may be. Each time is one more reply paid for from
/// a model that has not kept to the format so far.
const ASK_AGAIN_MOST: usize = 10;

/// The most characters `instructions` may hold. The text goes to the model
/// with every turn, which the person pays for, and the agent that offhand
/// serves can edit the config file, so a bound the file could raise would
/// be no bound. The text itself is the person's to set, up to this.
const INSTRUCTIONS_CHARS_MOST: usize = 4000;

/// The most characters one note of `app_notes` may hold, for the same
/// reason. One note goes with a turn, beside the instructions.
const NOTE_CHARS_MOST: usize = 2000;

/// How long offhand's own loop, `offhand run`, goes on with one task.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Run {
    /// The most replies of the model one task takes, whatever became of
    /// each. At least 1, at most `MAX_STEPS_MOST`.
    pub max_steps: usize,
    /// How many turns in a row may run no line and see the window read the
    /// same before the task is stopped. At least 1, at most
    /// `NO_PROGRESS_TURNS_MOST`.
    pub no_progress_turns: usize,
    /// How many times in a row the model is asked again after a reply that
    /// holds no command line, or one the grammar does not take. 0 gives up
    /// at the first such reply. At most `ASK_AGAIN_MOST`.
    pub ask_again: usize,
    /// What the person wants the model told about every task, in their
    /// own words. It is shown to the model beside offhand's own rules and
    /// changes none of them. Empty: nothing is added. At most
    /// `INSTRUCTIONS_CHARS_MOST` characters.
    pub instructions: String,
    /// Notes about one app each, keyed by the app's name as `offhand
    /// windows` lists it, with case folded as `--app` folds it. A run
    /// shows the model only the note of the app its window belongs to,
    /// once it has a window. No key is blank, no two keys fold to the same
    /// name, and no note holds more than `NOTE_CHARS_MOST` characters.
    pub app_notes: BTreeMap<String, String>,
}

impl Default for Run {
    fn default() -> Self {
        Self {
            max_steps: 30,
            no_progress_turns: 3,
            ask_again: 2,
            instructions: String::new(),
            app_notes: BTreeMap::new(),
        }
    }
}

impl Run {
    /// Fails when a value is out of bounds. An error names the setting.
    pub(super) fn check(&self) -> Result<(), Error> {
        for (key, value, least, most) in [
            ("max_steps", self.max_steps, 1, MAX_STEPS_MOST),
            (
                "no_progress_turns",
                self.no_progress_turns,
                1,
                NO_PROGRESS_TURNS_MOST,
            ),
            ("ask_again", self.ask_again, 0, ASK_AGAIN_MOST),
        ] {
            if value < least || value > most {
                return Err(Error::new(
                    ErrorCode::InvalidConfig,
                    format!("run.{key} must be at least {least} and at most {most}"),
                ));
            }
        }
        let chars = self.instructions.chars().count();
        if chars > INSTRUCTIONS_CHARS_MOST {
            return Err(Error::new(
                ErrorCode::InvalidConfig,
                format!(
                    "run.instructions holds {chars} characters, more than the \
                     {INSTRUCTIONS_CHARS_MOST} it may"
                ),
            ));
        }
        let mut folded = BTreeMap::new();
        for (app, note) in &self.app_notes {
            let invalid = |why: String| {
                Error::new(
                    ErrorCode::InvalidConfig,
                    format!("run.app_notes `{}` {why}", printable(app)),
                )
            };
            if app.trim().is_empty() {
                return Err(invalid("names no app".to_owned()));
            }
            let chars = note.chars().count();
            if chars > NOTE_CHARS_MOST {
                return Err(invalid(format!(
                    "holds {chars} characters, more than the {NOTE_CHARS_MOST} a note may"
                )));
            }
            if let Some(other) = folded.insert(fold(app), app) {
                return Err(invalid(format!(
                    "and `{}` name the same app, as case is folded",
                    printable(other)
                )));
            }
        }
        Ok(())
    }

    /// The note for the app named `app`, as a window lists it: the one
    /// whose key folds to the same name. None when no note is for it, or
    /// its note is blank.
    pub fn app_note(&self, app: &str) -> Option<(&str, &str)> {
        let app = fold(app);
        self.app_notes
            .iter()
            .find(|(key, _)| fold(key) == app)
            .filter(|(_, note)| !note.trim().is_empty())
            .map(|(key, note)| (key.as_str(), note.as_str()))
    }
}

/// `text` with case folded away, as `--app` folds an app's name.
fn fold(text: &str) -> String {
    text.to_uppercase().to_lowercase()
}
