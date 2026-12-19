//! The `[run]` settings.

use serde::Deserialize;

use crate::error::{Error, ErrorCode};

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
}

impl Default for Run {
    fn default() -> Self {
        Self {
            max_steps: 30,
            no_progress_turns: 3,
            ask_again: 2,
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
        Ok(())
    }
}
