//! The question only the person at the machine can answer: a message box
//! of the OS, with a deadline.
//!
//! The box is a window of this process, and this crate lists, reads and
//! acts on none of those (`window_list::ours`), so no caller of offhand can
//! press its button.
//!
//! It asks to be topmost, and is, above the window in front, whenever
//! Windows lets this process's window come forward. When Windows does not,
//! the box opens behind the window in front and is not topmost, and it
//! stays there: Windows moves a window up only for a process that may take
//! the foreground, and nothing here asks for the foreground.

use std::cell::Cell;
use std::time::Duration;

use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::Answer;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    IDOK, KillTimer, MB_DEFBUTTON2, MB_ICONWARNING, MB_OKCANCEL, MB_TOPMOST, MESSAGEBOX_RESULT,
    MSG, MessageBoxW, PM_REMOVE, PeekMessageW, PostQuitMessage, SetTimer, USER_TIMER_MAXIMUM,
    WM_QUIT,
};
use windows::core::HSTRING;

/// The title of the box, by which `window_list::asks` knows it.
pub(crate) const TITLE: &str = "offhand";

thread_local! {
    /// True once the deadline of this thread's message box has passed.
    static TIMED_OUT: Cell<bool> = const { Cell::new(false) };
}

/// The timer's callback. The message box's own message loop calls it, on
/// the thread that asked, when the deadline passes. A message loop ends
/// when its thread is asked to quit, and that closes the box: Microsoft's
/// way to give a message box a deadline ("How to create a timed message
/// box", KB 181934).
extern "system" fn deadline(_: HWND, _: u32, _: usize, _: u32) {
    TIMED_OUT.set(true);
    // SAFETY: the call takes a number and no pointer.
    unsafe { PostQuitMessage(0) };
}

fn failed(to: &str) -> Error {
    let os = windows::core::Error::from_thread();
    Error::new(
        ErrorCode::Io,
        format!("Windows could not {to}: {}", os.message()),
    )
}

/// Shows `question` as plain text with the buttons OK and Cancel, Cancel
/// being the default, and blocks until one is pressed, the box is closed,
/// or `wait` has passed. Only OK is a yes.
///
/// OK and Cancel, not Yes and No: Windows gives Yes the access key Y, so
/// one letter of whatever the person was typing would approve. OK has no
/// access key; Enter, Space and Esc all land on Cancel.
pub(crate) fn ask(question: &str, wait: Duration) -> Result<Answer, Error> {
    // A zero character would end the text there and hide what follows it.
    let text = HSTRING::from(question.replace('\0', "\u{fffd}"));
    // Windows caps a timer at `USER_TIMER_MAXIMUM`, about 24 days.
    let millis = u32::try_from(wait.as_millis())
        .map_or(USER_TIMER_MAXIMUM, |millis| millis.min(USER_TIMER_MAXIMUM));
    TIMED_OUT.set(false);
    // SAFETY: no window and no pointer is passed, and `deadline` has the
    // signature of a timer callback.
    let timer = unsafe { SetTimer(None, 0, millis, Some(deadline)) };
    if timer == 0 {
        // A box with no deadline would wait for ever, so none is shown.
        return Err(failed("start the question's deadline"));
    }
    let style = MB_OKCANCEL | MB_DEFBUTTON2 | MB_ICONWARNING | MB_TOPMOST;
    // SAFETY: both strings end in a zero and outlive the call, which
    // returns when the box has closed.
    let pressed = unsafe { MessageBoxW(None, &text, &HSTRING::from(TITLE), style) };
    let shown = if pressed == MESSAGEBOX_RESULT(0) {
        Err(failed("show the question"))
    } else {
        Ok(pressed)
    };
    // SAFETY: `timer` is the id `SetTimer` gave this thread just above. A
    // timer that is already gone leaves nothing to do.
    _ = unsafe { KillTimer(None, timer) };
    if TIMED_OUT.get() {
        // The box passed the request to quit on, for the loop around it.
        // There is none: it was only ever meant for the box, so it is
        // taken back, or it would close the next box as it opens.
        let mut request = MSG::default();
        // SAFETY: the pointer is to `request`, which the call fills.
        _ = unsafe { PeekMessageW(&raw mut request, None, WM_QUIT, WM_QUIT, PM_REMOVE) };
        return Ok(Answer::TimedOut);
    }
    // A wildcard is right here: the values are the OS's, not our enum.
    Ok(match shown? {
        IDOK => Answer::Yes,
        _ => Answer::No,
    })
}
