//! The `[run]` settings.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::Deserialize;

use crate::error::{Error, ErrorCode};
use crate::text::{fold, is_invisible, is_unprintable, shorten, visible};

/// The most `max_steps` may be. A step is one reply of the model, which
/// the person pays for, so the bound keeps a typo from asking for a run
/// with no end in sight.
const MAX_STEPS_MOST: usize = 1000;

/// The most `no_progress_turns` may be: more turns that do nothing than
/// this are a run that is stuck, whatever the task.
const NO_PROGRESS_TURNS_MOST: usize = 100;

/// The most `max_millis` may be: a day.
const MAX_MILLIS_MOST: u64 = 24 * 60 * 60 * 1000;

/// The most `max_questions` may be. A person who is asked more often than
/// this reads none of it.
const MAX_QUESTIONS_MOST: usize = 500;

/// The most `ask_again` may be. Each time is one more reply paid for from
/// a model that has not kept to the format so far.
const ASK_AGAIN_MOST: usize = 10;

/// The most `changing_texts` may be: a window in which more texts than this
/// keep changing is one at work, not one with a clock in it.
const CHANGING_TEXTS_MOST: usize = 20;

/// The most `remembers` may be. All of it goes to the model with each turn,
/// which the person pays for: at this many, the notes alone are 22,000 characters.
const REMEMBERS_MOST: usize = 100;

/// The most `retries` may be.
const RETRIES_MOST: usize = 10;

/// The most `retry_millis` may be. The pause doubles with each try.
const RETRY_MILLIS_MOST: u64 = 60_000;

/// The most characters `instructions` may hold, counted as the model is
/// sent them (see `sent_chars`). The text goes to the model with every
/// turn, which the person pays for, and the agent that offhand serves can
/// edit the config file, so a bound the file could raise would be no bound.
/// The text itself is the person's to set, up to this.
const INSTRUCTIONS_CHARS_MOST: usize = 4000;

/// The most characters one note of `app_notes` may hold, counted the same
/// way, for the same reason. One note goes with a turn, beside the
/// instructions.
const NOTE_CHARS_MOST: usize = 2000;

/// The most characters a key of `app_notes` may hold, with each character
/// that is sent as its escape counted as that escape: the key of the note
/// that goes with a turn goes with it.
const APP_CHARS_MOST: usize = 200;

/// How long offhand's own loop, `offhand run`, goes on with one task.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Run {
    /// The most replies of the model one task takes, whatever became of
    /// each. At least 1, at most `MAX_STEPS_MOST`.
    pub max_steps: usize,
    /// How long one task may take, in milliseconds, the time a question
    /// waits for the person and a reply for the model included. The line that
    /// runs when it is over runs to its end. At least 1, at most
    /// `MAX_MILLIS_MOST`.
    pub max_millis: u64,
    /// The most questions one task puts to the person at the machine. The
    /// first line that needs one more ends the task, and nobody is asked. 0
    /// ends it at the first such line. At most `MAX_QUESTIONS_MOST`.
    pub max_questions: usize,
    /// How many turns in a row may see the window read the same, and run
    /// no line or only lines sent before of that window, before the task is
    /// stopped. At least 1, at most `NO_PROGRESS_TURNS_MOST`.
    pub no_progress_turns: usize,
    /// How many times in a row the model is asked again after a reply that
    /// holds no command line, or one the grammar does not take. 0 gives up
    /// at the first such reply. At most `ASK_AGAIN_MOST`.
    pub ask_again: usize,
    /// How many times the model is asked again for one reply when its service
    /// failed for a moment: it was busy, was not reached, took too long or
    /// broke off. Nothing of such a reply was run. 0 ends the task at the
    /// first such failure. At most `RETRIES_MOST`.
    pub retries: usize,
    /// How long the first pause before that is, in milliseconds. Each one
    /// after it for the same reply is twice as long. At least 1, at most
    /// `RETRY_MILLIS_MOST`.
    pub retry_millis: u64,
    /// How many texts of the window may go on changing while the task ends
    /// as done, as a clock does: the model said `done`, was told which texts
    /// changed since, said it again, and nothing but the same ones changed.
    /// 0: `done` is taken only of a window that reads the same twice. At
    /// most `CHANGING_TEXTS_MOST`.
    pub changing_texts: usize,
    /// How many of its earlier replies the model is shown with each turn, and
    /// how many of the notes in them: the last ones. It keeps nothing else
    /// from one turn to the next. At least 1, at most `REMEMBERS_MOST`.
    pub remembers: usize,
    /// Whether a task that is one plain command, as `scroll down` or `open
    /// Notepad`, runs at once with no model asked. Its line passes the same
    /// checks. A run with `--script` asks its script in any case.
    pub plain_commands: bool,
    /// Whether the lines of a reply run while the model still writes the rest
    /// of it, each once it is whole: for an endpoint, and in background mode or
    /// a dry run. A reply that goes wrong further down has then run the lines
    /// before that place. Off: a reply is read whole first, and one with a
    /// line that is no command runs nothing.
    pub lines_as_they_arrive: bool,
    /// Whether each task that ended is added to `history_file`, for
    /// `offhand history` to list: when, the task in the person's words, the
    /// mode, how it ended, and how long it took. No text of the screen or
    /// the model is. The file grows until `offhand history --delete`.
    pub history: bool,
    /// The file of that list. A relative path is taken from the folder of the
    /// config file. Not empty.
    pub history_file: PathBuf,
    /// What the person wants the model told about every task, in their
    /// own words. It is shown to the model beside offhand's own rules and
    /// changes none of them. Empty: nothing is added. At most
    /// `INSTRUCTIONS_CHARS_MOST` characters, as the model is sent them.
    pub instructions: String,
    /// Notes about one app each, keyed by the app's name as `offhand
    /// windows` lists it, with case folded as `--app` folds it. A run
    /// shows the model only the note of the app its window belongs to,
    /// once it has a window. No key is blank or holds more than
    /// `APP_CHARS_MOST` characters, no two keys fold to the same name, and
    /// no note holds more than `NOTE_CHARS_MOST` characters, as the model
    /// is sent them.
    pub app_notes: BTreeMap<String, String>,
}

impl Default for Run {
    fn default() -> Self {
        Self {
            max_steps: 30,
            max_millis: 1_800_000,
            max_questions: 20,
            no_progress_turns: 3,
            ask_again: 2,
            retries: 2,
            retry_millis: 1000,
            changing_texts: 3,
            remembers: 10,
            plain_commands: true,
            lines_as_they_arrive: false,
            history: false,
            history_file: PathBuf::from("history.jsonl"),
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
            ("max_questions", self.max_questions, 0, MAX_QUESTIONS_MOST),
            ("retries", self.retries, 0, RETRIES_MOST),
            ("ask_again", self.ask_again, 0, ASK_AGAIN_MOST),
            (
                "changing_texts",
                self.changing_texts,
                0,
                CHANGING_TEXTS_MOST,
            ),
            ("remembers", self.remembers, 1, REMEMBERS_MOST),
        ] {
            if value < least || value > most {
                return Err(Error::new(
                    ErrorCode::InvalidConfig,
                    format!("run.{key} must be at least {least} and at most {most}"),
                ));
            }
        }
        for (key, value, most) in [
            ("max_millis", self.max_millis, MAX_MILLIS_MOST),
            ("retry_millis", self.retry_millis, RETRY_MILLIS_MOST),
        ] {
            if value < 1 || value > most {
                return Err(Error::new(
                    ErrorCode::InvalidConfig,
                    format!("run.{key} must be at least 1 and at most {most}"),
                ));
            }
        }
        if self.history_file.as_os_str().is_empty() {
            return Err(Error::new(
                ErrorCode::InvalidConfig,
                "run.history_file must name a file",
            ));
        }
        let chars = sent_chars(&self.instructions);
        if chars > INSTRUCTIONS_CHARS_MOST {
            return Err(Error::new(
                ErrorCode::InvalidConfig,
                format!(
                    "run.instructions holds {chars} characters as the model is sent it, more \
                     than the {INSTRUCTIONS_CHARS_MOST} it may"
                ),
            ));
        }
        let mut folded = BTreeMap::new();
        for (app, note) in &self.app_notes {
            let invalid = |why: String| {
                Error::new(
                    ErrorCode::InvalidConfig,
                    format!(
                        "run.app_notes `{}` {why}",
                        shorten(&visible(app), APP_CHARS_MOST)
                    ),
                )
            };
            let hidden = |c: char| c.is_whitespace() || is_invisible(c) || is_unprintable(c);
            if app.chars().all(hidden) {
                return Err(invalid("names no app".to_owned()));
            }
            let chars = visible(app).chars().count();
            if chars > APP_CHARS_MOST {
                return Err(invalid(format!(
                    "is a name of {chars} characters as the model is sent it, more than the \
                     {APP_CHARS_MOST} it may hold"
                )));
            }
            let chars = sent_chars(note);
            if chars > NOTE_CHARS_MOST {
                return Err(invalid(format!(
                    "holds {chars} characters as the model is sent it, more than the \
                     {NOTE_CHARS_MOST} a note may"
                )));
            }
            if let Some(other) = folded.insert(fold(app), app) {
                return Err(invalid(format!(
                    "and `{}` name the same app, as case is folded",
                    visible(other)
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

    /// `note` as the model is shown it: each line on a line of its own,
    /// indented by two spaces, with every character that could end a line,
    /// reorder it or hide in it written as its escape. So no note can
    /// write the line that closes the notes, and none holds a character
    /// the person who wrote the config file could not see.
    pub fn shown(note: &str) -> String {
        let lines = note.trim_end().trim_start_matches(['\r', '\n']).lines();
        lines.map(|line| format!("\n  {}", visible(line))).collect()
    }
}

/// How many characters of `note` the model is sent, from its first to its
/// last: `Run::shown` less the line break and the indent before the first
/// line. A character sent as its escape counts as the escape, and each
/// line after the first as three more, its line break and its indent.
fn sent_chars(note: &str) -> usize {
    Run::shown(note).chars().count().saturating_sub(3)
}
