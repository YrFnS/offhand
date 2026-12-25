//! A question at the terminal whose answer is not shown.

use std::io::{self, BufRead as _, IsTerminal as _, Write as _};

use offhand_core::error::{Error, ErrorCode};
use rustix::termios::{
    LocalModes, OptionalActions, SpecialCodeIndex, Termios, tcgetattr, tcsetattr,
};

/// What Ctrl+C sends where it does not end the program.
const CANCELS: u8 = 3;

/// The terminal as it was, which it is again once this is dropped, also when
/// the program panics.
struct AsItWas(Termios);

impl Drop for AsItWas {
    fn drop(&mut self) {
        // What was typed and not read yet is dropped with it: it may be a
        // part of a key.
        _ = tcsetattr(io::stdin(), OptionalActions::Flush, &self.0);
    }
}

/// Asks `question` and gives the line the person types, which is not shown.
/// None when they cancel. It asks at a terminal alone: what a program sends
/// would be in that program, and in what started it.
pub fn ask_hidden(question: &str) -> Result<Option<String>, Error> {
    if !io::stdin().is_terminal() {
        return Err(Error::new(
            ErrorCode::Unsupported,
            "a key is typed by the person at a terminal, and standard input is none",
        ));
    }
    let failed = |error: io::Error| {
        let message = format!("the terminal cannot be asked: {error}");
        Error::new(ErrorCode::Io, message)
    };
    let was = tcgetattr(io::stdin()).map_err(|error| failed(error.into()))?;
    let mut hidden = was.clone();
    hidden.local_modes &= !(LocalModes::ECHO | LocalModes::ECHONL);
    // Ctrl+C would end offhand here with the terminal left as it is made now.
    // So it ends the line in place of the program.
    hidden.local_modes &= !LocalModes::ISIG;
    hidden.special_codes[SpecialCodeIndex::VEOL] = CANCELS;
    let mut line = Vec::new();
    {
        let _back = AsItWas(was);
        tcsetattr(io::stdin(), OptionalActions::Flush, &hidden)
            .map_err(|error| failed(error.into()))?;
        // Once nothing typed is shown any more.
        let mut screen = io::stderr();
        _ = write!(screen, "{question}").and_then(|()| screen.flush());
        typed(&mut line).map_err(failed)?;
        _ = writeln!(screen);
    }
    answered(line)
}

/// Reads one line into `line`, ended by Enter, Ctrl+C or the end of the input.
fn typed(line: &mut Vec<u8>) -> io::Result<()> {
    let mut input = io::stdin().lock();
    loop {
        let read = input.fill_buf()?;
        let (none, ends) = (read.is_empty(), [b'\n', CANCELS]);
        line.extend_from_slice(read);
        let read = read.len();
        input.consume(read);
        if none || line.last().is_some_and(|last| ends.contains(last)) {
            return Ok(());
        }
    }
}

/// The answer in `line`, as the terminal gave it.
pub(crate) fn answered(mut line: Vec<u8>) -> Result<Option<String>, Error> {
    if line.contains(&CANCELS) || line.is_empty() {
        return Ok(None);
    }
    line.pop_if(|last| *last == b'\n');
    let text = String::from_utf8(line);
    text.map(Some)
        .map_err(|_| Error::new(ErrorCode::Io, "what was typed is no text"))
}
