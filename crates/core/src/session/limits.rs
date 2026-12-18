//! How much one line may ask for.

use crate::actions::Command;
use crate::config::Limits;
use crate::error::{Error, ErrorCode};

/// Stops a line that asks for more than its setting allows, with the code
/// a batch of too many lines gets.
pub(super) fn check(command: &Command, limits: &Limits) -> Result<(), Error> {
    let over = match command {
        Command::Wait { millis } => (*millis > limits.wait_millis).then(|| {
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
        Command::Click { .. }
        | Command::Move { .. }
        | Command::Drag { .. }
        | Command::Scroll { .. }
        | Command::Set { .. }
        | Command::Focus { .. }
        | Command::Open { .. }
        | Command::Confirm { .. } => None,
    };
    over.map_or(Ok(()), |message| {
        Err(Error::new(ErrorCode::InvalidCommand, message))
    })
}
