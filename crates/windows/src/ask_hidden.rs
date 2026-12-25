//! A question at the console whose answer is not shown.

use std::io::{self, IsTerminal as _, Write as _};
use std::os::windows::io::AsRawHandle as _;

use offhand_core::error::{Error, ErrorCode};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Console::{
    CONSOLE_MODE, ENABLE_ECHO_INPUT, GetConsoleMode, SetConsoleMode,
};

/// The console as it was, which it is again once this is dropped, also when
/// the program panics.
struct AsItWas(HANDLE, CONSOLE_MODE);

impl Drop for AsItWas {
    fn drop(&mut self) {
        // SAFETY: the handle is the process's own standard input, which stays
        // open for as long as it runs.
        _ = unsafe { SetConsoleMode(self.0, self.1) };
    }
}

fn unsupported(why: &str) -> Error {
    Error::new(
        ErrorCode::Unsupported,
        format!("a key is typed by the person at a console, and {why}"),
    )
}

/// Asks `question` and gives the line the person types, which is not shown.
/// None when the input ended. It asks at a console alone: what a program sends
/// would be in that program, and in what started it.
pub fn ask_hidden(question: &str) -> Result<Option<String>, Error> {
    let input = io::stdin();
    if !input.is_terminal() {
        return Err(unsupported("standard input is none"));
    }
    let console = HANDLE(input.as_raw_handle());
    let mut was = CONSOLE_MODE::default();
    // SAFETY: the handle is the process's own standard input, and the pointer
    // is to `was`, which the call fills.
    unsafe { GetConsoleMode(console, &raw mut was) }
        .map_err(|_| unsupported("this terminal is none of Windows' own; use PowerShell or cmd"))?;
    let mut line = String::new();
    {
        let _back = AsItWas(console, was);
        let hidden = CONSOLE_MODE(was.0 & !ENABLE_ECHO_INPUT.0);
        // SAFETY: the handle is the process's own standard input.
        unsafe { SetConsoleMode(console, hidden) }
            .map_err(|_| unsupported("this one cannot be told to hide what is typed"))?;
        // Once nothing typed is shown any more.
        let mut screen = io::stderr();
        _ = write!(screen, "{question}").and_then(|()| screen.flush());
        input.read_line(&mut line).map_err(|error| {
            Error::new(
                ErrorCode::Io,
                format!("the console cannot be read: {error}"),
            )
        })?;
        _ = writeln!(screen);
    }
    if line.is_empty() {
        return Ok(None);
    }
    Ok(Some(line.trim_end_matches(['\r', '\n']).to_owned()))
}
