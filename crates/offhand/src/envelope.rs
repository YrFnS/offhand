//! Prints what a command found, as text or as the JSON envelope.

use std::fmt::Display;
use std::io::{self, Write};
use std::process::ExitCode;

use offhand_core::error::{Error, ErrorCode};
use offhand_core::output;
use offhand_core::text::printable;
use serde_json::Value;

/// Writes `text` to standard output. An output that is closed or full,
/// which `offhand help | head -1` leaves, is an `io` error: `print!`
/// would panic on it.
pub fn print(text: impl Display) -> Result<(), Error> {
    let mut out = io::stdout().lock();
    write!(out, "{text}")
        .and_then(|()| out.flush())
        .map_err(|error| {
            Error::new(
                ErrorCode::Io,
                format!("writing to standard output: {error}"),
            )
        })
}

/// How a command that failed says why, for a person and a script: the code
/// first, as the answer about a batch puts it.
pub fn failed(error: &Error) -> String {
    let (code, message) = (error.code.as_str(), printable(&error.message));
    format!("offhand: {code}: {message}")
}

/// `code` for what was printed. What was not is said on standard error,
/// which may be closed as well, and ends with a failure.
fn ended(printed: Result<(), Error>, code: ExitCode) -> ExitCode {
    match printed {
        Ok(()) => code,
        Err(error) => {
            _ = writeln!(io::stderr(), "{}", failed(&error));
            ExitCode::FAILURE
        }
    }
}

/// Prints `text`, which is all a command has to say.
pub fn show(text: impl Display) -> ExitCode {
    ended(print(text), ExitCode::SUCCESS)
}

/// What a command's result prints, as text and as the JSON envelope, and
/// the code the command ends with. This is the one place that decides the
/// envelope's `ok` and the code, so `ok` is true exactly when the code is 0.
/// `good` is false for a command that has something to show and did not do
/// what it was asked: it ends with 1 and keeps what it shows in `data`,
/// which says why. An error has no `data`, and `good` says nothing of it.
pub fn ending(
    command: &str,
    result: Result<(String, Value), Error>,
    good: bool,
) -> (Result<String, Error>, Value, u8) {
    match result {
        Ok((text, data)) => (
            Ok(text),
            output::shown(command, good, data),
            u8::from(!good),
        ),
        Err(error) => {
            let envelope = output::failure(command, &error);
            (Err(error), envelope, 1)
        }
    }
}

/// Prints a command's result as the JSON envelope on one line: the last of
/// a command that prints a line for each thing it did. `good` is as for
/// `ending`.
pub fn report_line(command: &str, result: Result<(String, Value), Error>, good: bool) -> ExitCode {
    let (_, envelope, code) = ending(command, result, good);
    ended(print(format_args!("{envelope}\n")), ExitCode::from(code))
}

/// Prints a command's result as text or as the JSON envelope. `good` is as
/// for `ending`.
pub fn report_as(
    command: &str,
    json: bool,
    result: Result<(String, Value), Error>,
    good: bool,
) -> ExitCode {
    let (text, envelope, code) = ending(command, result, good);
    let printed = if json {
        print(format_args!("{envelope:#}\n"))
    } else {
        text.and_then(print)
    };
    ended(printed, ExitCode::from(code))
}

/// `report_as` for a command that did what it was asked whenever it has a
/// result to show.
pub fn report(command: &str, json: bool, result: Result<(String, Value), Error>) -> ExitCode {
    report_as(command, json, result, true)
}

/// Says `warning` on standard error, beside what the command prints. One
/// that cannot be written changes nothing of what was done.
pub fn warn(warning: &str) {
    _ = writeln!(io::stderr(), "offhand: warning: {}", printable(warning));
}
