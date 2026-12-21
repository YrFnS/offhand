//! The `[harness]` settings: the person's own CLI harness as the model of
//! `offhand run`.
//!
//! No harness is the default. The window's text goes to the harness the
//! person names here and to no other, and with none named `offhand run`
//! asks nobody.

use serde::Deserialize;

use crate::error::{Error, ErrorCode};

/// The most characters `model` may hold: longer than any model's name, and
/// short enough for an error to print whole.
const MODEL_CHARS_MOST: usize = 200;

/// A CLI harness `offhand run` can ask for its replies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum HarnessName {
    /// No harness: `offhand run` has only the script its command line
    /// names.
    #[default]
    None,
    /// Claude Code, whose program is `claude`.
    Claude,
    /// OpenAI's Codex CLI, whose program is `codex`.
    Codex,
}

impl HarnessName {
    /// The name as the config file writes it.
    pub const fn word(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Claude => "claude",
            Self::Codex => "codex",
        }
    }
}

/// Which harness `offhand run` asks when its command line names no script,
/// and how.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Harness {
    /// The harness that is asked: `none`, `claude` or `codex`.
    pub name: HarnessName,
    /// The model the harness is asked for, as the harness names it. Empty:
    /// the harness's own choice. It holds no space, does not start with
    /// `-`, and is at most `MODEL_CHARS_MOST` characters.
    pub model: String,
    /// The longest one reply may take, in milliseconds, before the harness
    /// is ended and the run with it. At least 1.
    pub reply_millis: u32,
    /// Whether the harness's program for the next reply is started ahead,
    /// while this reply is awaited and its lines run, so that a reply does
    /// not wait for the program to start. Off: the program is started when
    /// its reply is asked for, and prints it as plain text. `codex` is
    /// always started so: its program cannot wait for a turn.
    pub standby: bool,
}

impl Default for Harness {
    fn default() -> Self {
        Self {
            name: HarnessName::None,
            model: String::new(),
            reply_millis: 120_000,
            standby: true,
        }
    }
}

impl Harness {
    /// Fails when a value is out of bounds. An error names the setting.
    pub(super) fn check(&self) -> Result<(), Error> {
        let invalid = |why: &str| Err(Error::new(ErrorCode::InvalidConfig, why));
        if self.reply_millis == 0 {
            return invalid("harness.reply_millis must be at least 1");
        }
        // The name is handed to the harness's program as one argument, and
        // the agent that offhand serves can edit the config file: a name
        // that reads as an option of that program is none.
        let odd = |c: char| c.is_whitespace() || c.is_control();
        if self.model.starts_with('-') || self.model.chars().any(odd) {
            return invalid(
                "harness.model must be the name of a model: no space, and no `-` at its start",
            );
        }
        if self.model.chars().count() > MODEL_CHARS_MOST {
            return invalid("harness.model must be at most 200 characters");
        }
        Ok(())
    }
}
