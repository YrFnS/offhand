//! How much one line may ask for.

use super::batch::Session;
use crate::actions::Command;
use crate::config::Limits;
use crate::error::{Error, ErrorCode};

impl Session {
    /// Whether the session has taken up every line `limits.session_lines`
    /// allows: from then on each line is `refused`, and it still observes.
    /// Two sessions of one server have one count, whichever took a line.
    pub fn used_up(&self) -> bool {
        self.stop_key.side.used_up(self.limits.session_lines)
    }
}

/// Stops a line that asks for more than its setting allows, with the code
/// a batch of too many lines gets.
pub(super) fn check(command: &Command, limits: &Limits) -> Result<(), Error> {
    let over = match command {
        Command::Clipboard { does } => super::clipboard::too_long(does, limits),
        Command::Named(named) => return check(named.line(), limits),
        Command::Wait { millis }
        | Command::WaitFor {
            millis: Some(millis),
            ..
        } => (*millis > limits.wait_millis).then(|| {
            format!(
                "`wait {millis}` is longer than limits.wait_millis allows ({})",
                limits.wait_millis
            )
        }),
        Command::Key { presses } => presses
            .iter()
            .find(|press| press.repeat > limits.key_repeats)
            .map(|press| {
                format!(
                    "`{press}` repeats more than limits.key_repeats allows ({})",
                    limits.key_repeats
                )
            }),
        Command::Type { text } => {
            let chars = text.chars().count();
            (chars > limits.type_chars).then(|| {
                format!(
                    "`type` sends {chars} characters, more than limits.type_chars allows ({})",
                    limits.type_chars
                )
            })
        }
        Command::Set { value, .. } => {
            let chars = value.chars().count();
            (chars > limits.set_chars).then(|| {
                format!(
                    "`set` puts in {chars} characters, more than limits.set_chars allows ({})",
                    limits.set_chars
                )
            })
        }
        // A scroll with no amount turns by the owner's own setting.
        Command::Scroll { amount, .. } => amount.filter(|steps| *steps > limits.scroll_steps).map(
            |steps| {
                format!(
                    "`scroll` asks for {steps} steps, more than limits.scroll_steps allows ({})",
                    limits.scroll_steps
                )
            },
        ),
        Command::WaitFor { millis: None, .. }
        | Command::Click { .. }
        | Command::Move { .. }
        | Command::Hold { .. }
        | Command::Release { .. }
        | Command::Drag { .. }
        | Command::Focus { .. }
        | Command::State { .. }
        // What a `window` line may ask for depends on the displays, which
        // are read when it runs (see `window`).
        | Command::Window { .. }
        | Command::Open { .. }
        | Command::Close { .. }
        | Command::Shape(_)
        | Command::Clear
        | Command::Upload { .. }
        | Command::Confirm { .. } => None,
    };
    over.map_or(Ok(()), |message| {
        Err(Error::new(ErrorCode::InvalidCommand, message))
    })
}
