//! The C library: `include/offhand.h` says what each function does. This file
//! turns C's pointers into Rust and back, and does nothing else: the session
//! is `offhand::inside`.
//!
//! The only `unsafe` here is what C hands over. Each function says in its
//! `# Safety` part what the caller has to keep to, which is what the header
//! asks. No panic leaves a function: it is an answer like any other failure.

use std::ffi::{CStr, CString, c_char, c_int};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr;
use std::sync::{Mutex, PoisonError};

use offhand::inside::{Answer, Session, Settings};
use offhand_core::desktop::{Desktop, Desktops};
use offhand_core::error::{Error, ErrorCode};
use serde_json::{Value, json};

#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
mod broken_pipe;
#[cfg(all(
    test,
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
mod broken_pipe_tests;
#[cfg(test)]
mod tests;

#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
use broken_pipe::Blocked;

/// Elsewhere a broken pipe is an error to begin with, or offhand has no
/// platform to write to.
#[cfg(not(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
)))]
struct Blocked;

#[cfg(not(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
)))]
impl Blocked {
    const fn new() -> Self {
        Self
    }
}

const DONE: c_int = 0;
const REFUSED: c_int = 1;
const FAILED: c_int = 2;

/// What `offhand_session` is to C.
pub struct Held(Mutex<Session>);

/// Opens a session.
///
/// # Safety
///
/// `mode`, `desktop`, `config` and `name` are each null or a string that ends
/// with a zero byte. `session` is null or can be written to, and so is
/// `answer`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn offhand_open(
    mode: *const c_char,
    desktop: *const c_char,
    config: *const c_char,
    name: *const c_char,
    session: *mut *mut Held,
    answer: *mut *mut c_char,
) -> c_int {
    // SAFETY: the caller keeps to what this function asks of `session`.
    unsafe { put(session, ptr::null_mut()) };
    let opened = guarded(|| {
        if session.is_null() {
            return Err(invalid("`session` is NULL"));
        }
        // SAFETY: the caller keeps to what this function asks of the four.
        let (mode, desktop, config, name) = unsafe {
            (
                text(mode, "mode")?,
                text(desktop, "desktop")?,
                text(config, "config")?,
                text(name, "name")?,
            )
        };
        Session::open(Settings {
            mode: mode.map(str::parse).transpose()?,
            desktop: desktop.map(place).transpose()?,
            config: config.map(Into::into),
            name: name.unwrap_or("a program").to_owned(),
        })
    });
    let said = match opened {
        Ok(opened) => {
            let held = Box::into_raw(Box::new(Held(Mutex::new(opened))));
            // SAFETY: as above, and it is not null here.
            unsafe { put(session, held) };
            None
        }
        Err(error) => Some(said(&error)),
    };
    let code = if said.is_some() { FAILED } else { DONE };
    // SAFETY: the caller keeps to what this function asks of `answer`.
    unsafe { put(answer, said.map_or(ptr::null_mut(), given)) };
    code
}

/// Reads a window.
///
/// # Safety
///
/// `session` is null or came from `offhand_open` and was not closed. `app` is
/// null or a string that ends with a zero byte. `snapshot` is null or can be
/// written to, and so is `answer`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn offhand_observe(
    session: *mut Held,
    app: *const c_char,
    snapshot: *mut u64,
    answer: *mut *mut c_char,
) -> c_int {
    let read = guarded(|| {
        // SAFETY: the caller keeps to what this function asks of both.
        let (session, app) = unsafe { (held(session)?, text(app, "app")?) };
        with(session, |session| {
            session.text("observe", json!({ "app": app }))
        })
    });
    // SAFETY: the caller keeps to what this function asks of both.
    unsafe { answered(read, snapshot, answer) }
}

/// Runs command lines in the window that was read last.
///
/// # Safety
///
/// `session` is null or came from `offhand_open` and was not closed. `lines` is
/// null or a string that ends with a zero byte. `snapshot` is null or can be
/// read and written to. `answer` is null or can be written to.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn offhand_act(
    session: *mut Held,
    snapshot: *mut u64,
    lines: *const c_char,
    answer: *mut *mut c_char,
) -> c_int {
    let ran = guarded(|| {
        // SAFETY: the caller keeps to what this function asks of the three.
        let (session, lines, number) = unsafe {
            (
                held(session)?,
                text(lines, "lines")?.ok_or_else(|| invalid("`lines` is NULL"))?,
                (snapshot.as_ref()).ok_or_else(|| invalid("`snapshot` is NULL"))?,
            )
        };
        let arguments = json!({ "snapshot": number, "commands": lines });
        with(session, |session| session.text("act", arguments))
    });
    // SAFETY: the caller keeps to what this function asks of both.
    unsafe { answered(ran, snapshot, answer) }
}

/// Calls any tool of the session.
///
/// # Safety
///
/// `session` is null or came from `offhand_open` and was not closed. `tool` and
/// `arguments` are each null or a string that ends with a zero byte. `answer`
/// is null or can be written to.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn offhand_call(
    session: *mut Held,
    tool: *const c_char,
    arguments: *const c_char,
    answer: *mut *mut c_char,
) -> c_int {
    let called = guarded(|| {
        // SAFETY: the caller keeps to what this function asks of the three.
        let (session, tool, arguments) = unsafe {
            (
                held(session)?,
                text(tool, "tool")?.ok_or_else(|| invalid("`tool` is NULL"))?,
                text(arguments, "arguments")?,
            )
        };
        let arguments: Value = serde_json::from_str(arguments.unwrap_or("{}"))
            .map_err(|error| invalid(&format!("`arguments` is not JSON: {error}")))?;
        let result = with(session, |session| session.tool(tool, arguments))?;
        Ok(Answer {
            done: result["isError"] != true,
            text: result.to_string(),
        })
    });
    // SAFETY: the caller keeps to what this function asks of `answer`.
    unsafe { answered(called, ptr::null_mut(), answer) }
}

/// Frees a string that a call gave.
///
/// # Safety
///
/// `text` is null or came from a function of this library and was not freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn offhand_free(text: *mut c_char) {
    if !text.is_null() {
        // SAFETY: `given` made it with `CString::into_raw`, and nobody freed
        // it, as the caller keeps to.
        drop(unsafe { CString::from_raw(text) });
    }
}

/// Ends a session.
///
/// # Safety
///
/// `session` is null or came from `offhand_open` and was not closed, and no
/// other call uses it now or later.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn offhand_close(session: *mut Held) {
    if !session.is_null() {
        // SAFETY: `offhand_open` made it with `Box::into_raw`, and this is the
        // one use of it that is left, as the caller keeps to.
        let session = unsafe { Box::from_raw(session) };
        _ = guarded(|| {
            drop(session);
            Ok(())
        });
    }
}

/// What `run` gives, with a panic as an error: one that crossed into C would
/// end the program, as a pipe that broke would (`broken_pipe`).
fn guarded<T>(run: impl FnOnce() -> Result<T, Error>) -> Result<T, Error> {
    let _blocked = Blocked::new();
    catch_unwind(AssertUnwindSafe(run))
        .unwrap_or_else(|_| Err(Error::new(ErrorCode::Io, "offhand broke down")))
}

/// Runs `call` on the session once no other thread does.
fn with<T>(held: &Held, call: impl FnOnce(&mut Session) -> T) -> T {
    call(&mut held.0.lock().unwrap_or_else(PoisonError::into_inner))
}

/// Writes what became of a call where C asked for it, and gives its code.
///
/// # Safety
///
/// `snapshot` is null or can be written to, and so is `answer`.
unsafe fn answered(
    result: Result<Answer, Error>,
    snapshot: *mut u64,
    answer: *mut *mut c_char,
) -> c_int {
    let (code, text) = match result {
        Ok(Answer { text, done: true }) => (DONE, text),
        Ok(Answer { text, done: false }) => (REFUSED, text),
        Err(error) => (FAILED, said(&error)),
    };
    if let Some(number) = number(&text) {
        // SAFETY: the caller keeps to what this function asks of it.
        unsafe { put(snapshot, number) };
    }
    // SAFETY: the caller keeps to what this function asks of it.
    unsafe { put(answer, given(text)) };
    code
}

/// The desktops that `word` names.
fn place(word: &str) -> Result<Desktops, Error> {
    if word == Desktops::Both.as_str() {
        return Ok(Desktops::Both);
    }
    word.parse::<Desktop>().map(Desktops::from)
}

/// The number of the reading in an answer: the last line that begins with
/// `snapshot`. No line of a window does: a text that was read from one stands
/// in quotes and cannot begin a line.
fn number(answer: &str) -> Option<u64> {
    let lines = answer.lines().rev();
    let named = lines.filter_map(|line| line.strip_prefix("snapshot "));
    let mut numbers = named.filter_map(|rest| {
        let digits = rest.split(|letter: char| !letter.is_ascii_digit());
        digits.into_iter().next()?.parse().ok()
    });
    numbers.next()
}

fn said(error: &Error) -> String {
    format!("{}: {}", error.code.as_str(), error.message)
}

fn invalid(message: &str) -> Error {
    Error::new(ErrorCode::InvalidArgs, message)
}

/// `text` for C, which frees it with `offhand_free`. A zero byte would end it
/// early, so it holds none.
fn given(text: String) -> *mut c_char {
    CString::new(text.replace('\0', "\u{fffd}")).map_or(ptr::null_mut(), CString::into_raw)
}

/// The session behind C's pointer.
///
/// # Safety
///
/// `session` is null or came from `offhand_open` and is not closed for as long
/// as the result is used.
unsafe fn held<'a>(session: *mut Held) -> Result<&'a Held, Error> {
    // SAFETY: not null, it is what `offhand_open` made, as the caller keeps to.
    // Several threads may share it: what is in it is behind a lock.
    unsafe { session.as_ref() }.ok_or_else(|| invalid("`session` is NULL"))
}

/// The string behind C's pointer. None for null.
///
/// # Safety
///
/// `text` is null or a string that ends with a zero byte, and nobody changes it
/// for as long as the result is used.
unsafe fn text<'a>(text: *const c_char, name: &str) -> Result<Option<&'a str>, Error> {
    if text.is_null() {
        return Ok(None);
    }
    // SAFETY: not null, it ends with a zero byte, as the caller keeps to.
    let text = unsafe { CStr::from_ptr(text) };
    text.to_str()
        .map(Some)
        .map_err(|_| invalid(&format!("`{name}` is not UTF-8")))
}

/// Writes `value` to `place`, unless that is null.
///
/// # Safety
///
/// `place` is null or can be written to.
unsafe fn put<T>(place: *mut T, value: T) {
    if !place.is_null() {
        // SAFETY: it can be written to, as the caller keeps to. What was there
        // may be nothing yet, so it is not read or dropped.
        unsafe { place.write(value) };
    }
}
