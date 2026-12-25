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

/// Prints a command's result as the JSON envelope on one line: the last of
/// a command that prints a line for each thing it did.
pub fn report_line(command: &str, result: Result<(String, Value), Error>) -> ExitCode {
    let (line, code) = match result {
        Ok((_, data)) => (output::success(command, data), ExitCode::SUCCESS),
        Err(error) => (output::failure(command, &error), ExitCode::FAILURE),
    };
    ended(print(format_args!("{line}\n")), code)
}

/// Prints a command's result as text or as the JSON envelope.
pub fn report(command: &str, json: bool, result: Result<(String, Value), Error>) -> ExitCode {
    let code = if result.is_ok() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    };
    let printed = match result {
        Ok((_, data)) if json => print(format_args!("{:#}\n", output::success(command, data))),
        Ok((text, _)) => print(text),
        Err(error) if json => print(format_args!("{:#}\n", output::failure(command, &error))),
        Err(error) => Err(error),
    };
    ended(printed, code)
}

/// Says `warning` on standard error, beside what the command prints. One
/// that cannot be written changes nothing of what was done.
pub fn warn(warning: &str) {
    _ = writeln!(io::stderr(), "offhand: warning: {}", printable(warning));
}
