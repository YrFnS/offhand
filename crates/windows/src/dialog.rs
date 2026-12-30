//! The question only the person at the machine can answer: a small window
//! of offhand's own, with the buttons OK and Cancel and a deadline.
//!
//! **It takes nothing from the person.** The window is made without the
//! style that would let it be activated and is shown with the flag that
//! does not activate, as the watch window is (`own_desktop::view`). No call
//! here asks for the keyboard or for the front, so what the person types
//! goes on into their own app, and no key is read: none answers. It is
//! above every other window, the one in front included, and each look puts
//! it back there. Windows keeps a few things above all else, such as the
//! lock screen and a game that has the whole display to itself, and those
//! cover it.
//!
//! **Who may answer.** Only a click does: a press of the left button and
//! its release, both inside the same button and both by a mouse or a
//! touchpad of the machine, with the pointer on that button all the while.
//! - Only what comes out of the part of this thread's queue that holds
//!   mouse and keyboard input is looked at (`next`). A message a program
//!   posts waits in another part, and one it sends is in no queue at all,
//!   so neither is ever a press.
//! - Of each press and release Windows is asked where it came from
//!   (`source`). Input a program injects, which is how offhand and UI
//!   Automation click, is marked as injected, by Microsoft's account of
//!   `INPUT_MESSAGE_ORIGIN_ID`, and does not count.
//! - The buttons are text and no controls: no accessibility action presses
//!   them, and they answer no message.
//! - A press in the first `GRACE` after the window is shown is ignored, and
//!   its release with it, and so is a release whose press this window did
//!   not see (`judge`). The time is the one Windows stamped on the press,
//!   not the one it was read at (`after`): a press can wait in the queue.
//! - A press is forgotten once the pointer is off its button. Its release
//!   may then go to another window, where it is not seen.
//!
//! What does not count is no answer either: the question stays until its
//! deadline. Only OK is a yes. A finger or a pen on the screen does not
//! answer, and neither does a mouse that another program plays, as one for
//! remote control does.
//!
//! **The limit.** Windows reports as the machine's own what a program posts
//! that may pass for an assistive tool (`uiAccess`: a signed program in a
//! folder only an administrator writes to), and what a driver makes up.
//!
//! **Not a window anyone reads or acts on.** It is a window of this
//! process, known by its class and title too (`window_list::asks`), and
//! this crate lists, reads and acts on none of those.
//!
//! **Nothing sent moves it or holds it.** The window and its parts hand
//! Windows only the few messages that draw, read and end a window
//! (`serve`). A message that would move, size, minimise or hide it, or open
//! a menu of it, is answered with nothing done: Windows does those in a
//! loop of its own that takes the mouse, changes the pointer of the whole
//! session and does not look at a deadline.
//!
//! **One at a time.** A question waits until no other question of an
//! offhand of this session is on the screen (`turn`), and the wait is part
//! of its own time.
//!
//! **No answer is no.** The deadline, a request to close the window, which
//! any program can post, and its end by any other hand are no yes. A
//! question that Windows did not show above the other windows, or that
//! does not fit the display whole, is not asked; one that is later found
//! minimised, hidden, moved or of another size is taken away, and the line
//! is refused.

#[cfg(test)]
mod clicked_tests;
#[cfg(test)]
mod held_tests;
#[cfg(test)]
mod mouse_keys_tests;
mod place;
#[cfg(test)]
mod place_tests;
mod pointer;
mod serve;
#[cfg(test)]
mod serve_tests;
#[cfg(test)]
mod shown_tests;
mod turn;
#[cfg(test)]
mod turn_tests;
#[cfg(test)]
mod watching_tests;
mod window;
#[cfg(test)]
mod window_tests;

use std::time::{Duration, Instant};

use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::Answer;
use windows::Win32::Foundation::WAIT_FAILED;
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::UI::Input::{
    GetCurrentInputMessageSource, IMDT_MOUSE, IMDT_TOUCHPAD, IMO_HARDWARE,
    INPUT_MESSAGE_DEVICE_TYPE, INPUT_MESSAGE_ORIGIN_ID, INPUT_MESSAGE_SOURCE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, MSG, MWMO_NONE, MsgWaitForMultipleObjectsEx, PEEK_MESSAGE_REMOVE_TYPE,
    PM_QS_INPUT, PM_QS_PAINT, PM_QS_POSTMESSAGE, PM_QS_SENDMESSAGE, PM_REMOVE, PeekMessageW,
    PostQuitMessage, QS_ALLINPUT, USER_TIMER_MAXIMUM, WM_MOUSEMOVE, WM_QUIT,
};

pub(crate) use self::turn::{Turn, taken};
pub(crate) use self::window::CLASS;
use self::window::Shown;
#[cfg(test)]
pub(crate) use self::window::class;

/// The title of the window, by which `window_list::asks` knows it.
pub(crate) const TITLE: &str = "offhand";

/// How long after the window is shown a press is ignored, and its release
/// with it: the same time as on Linux (`dialog_judge`). It guards the
/// person's own double click, or a click aimed at what was there a moment
/// ago, which would land on a button the window opened under the pointer.
/// A caller of offhand can open the question at a time it picks, so no
/// press this early is believed.
pub(crate) const GRACE: Duration = Duration::from_millis(500);

/// How long the question waits at most between two looks at its deadline
/// and at where it stands among the windows.
const TICK: Duration = Duration::from_millis(50);

/// Whether a question of any offhand of this session has its turn now: it is
/// shown, or is about to be (`turn`). Nothing an agent drew shows meanwhile
/// (`drawn`), and the question hides it all itself before it shows (`ask`).
pub(crate) fn asked() -> bool {
    taken(turn::NAME)
}

/// A button of the question.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Button {
    Yes,
    No,
}

/// One press or release of the left button, as the question read it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Click {
    pub(crate) release: bool,
    /// The device and the origin Windows names for it (`source`).
    pub(crate) from: INPUT_MESSAGE_SOURCE,
    /// The button the pointer was on, where the question's window shows.
    pub(crate) on: Option<Button>,
    /// How long the window had been shown.
    pub(crate) after: Duration,
}

/// How long after the window was shown a press or a release happened: by
/// the time Windows stamped on it, where `shown` is that clock's time when
/// the window was shown, and no longer than the time that has `passed`
/// since. A program can keep the question's thread busy, and a press from
/// the first moment is then read late.
///
/// Microsoft describes both times as milliseconds since the system was
/// started and names neither beside the other, so `clicked_tests` reads
/// them together.
pub(crate) fn after(shown: u32, stamped: u32, passed: Duration) -> Duration {
    // The clock starts again about every 49 days, and a stamp from before
    // the window was shown reads as less than nothing.
    let since = stamped.wrapping_sub(shown) as i32;
    Duration::from_millis(u64::try_from(since).unwrap_or(0)).min(passed)
}

/// What the question made of one press or release of the left button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Verdict {
    /// It came in the first `GRACE` after the window was shown.
    TooEarly,
    /// It was on neither button, or where another window showed.
    OffTheButtons,
    /// It was in time and on a button, and no mouse or touchpad of the
    /// machine sent it.
    NotFromADevice,
    /// A press that counts: this button is held.
    Held(Button),
    /// A release that counts, and no press is held on its button.
    NoPressThere,
    /// A press and its release on one button.
    Answers(Answer),
}

/// What `click` is to the question. `pressed` is the button the press that
/// is held went down on. Whose click it was is asked last, so that verdict
/// says the time and the place were right.
pub(crate) fn judge(pressed: &mut Option<Button>, click: Click) -> Verdict {
    let person = real(click.from.deviceType, click.from.originId);
    let in_time = click.after >= GRACE;
    let held = pressed.is_some() && *pressed == click.on;
    let verdict = if !in_time {
        Verdict::TooEarly
    } else if !person && click.on.is_some() {
        Verdict::NotFromADevice
    } else {
        match click.on {
            None => Verdict::OffTheButtons,
            Some(on) if !click.release => Verdict::Held(on),
            Some(Button::Yes) if held => Verdict::Answers(Answer::Yes),
            Some(Button::No) if held => Verdict::Answers(Answer::No),
            Some(_) => Verdict::NoPressThere,
        }
    };
    if !click.release {
        // Any press takes the place of the one before it.
        *pressed = click.on.filter(|_| person && in_time);
    } else if person && in_time {
        *pressed = None;
    }
    verdict
}

/// Whether input of this device and origin is a mouse or a touchpad of the
/// machine. Injected input has another origin, and a message that is no
/// input has none.
pub(crate) fn real(device: INPUT_MESSAGE_DEVICE_TYPE, origin: INPUT_MESSAGE_ORIGIN_ID) -> bool {
    origin == IMO_HARDWARE && (device == IMDT_MOUSE || device == IMDT_TOUCHPAD)
}

/// The device and the origin Windows names for the message this thread
/// took from its queue last. Neither when Windows will not say.
pub(crate) fn source() -> INPUT_MESSAGE_SOURCE {
    let mut source = INPUT_MESSAGE_SOURCE::default();
    // SAFETY: the pointer is to `source`, which the call fills.
    match unsafe { GetCurrentInputMessageSource(&raw mut source) } {
        Ok(()) => source,
        Err(_) => INPUT_MESSAGE_SOURCE::default(),
    }
}

/// The mouse and keyboard input in this thread's queue, and nothing a
/// program posted or sent.
pub(crate) const INPUT: PEEK_MESSAGE_REMOVE_TYPE = PM_QS_INPUT;

/// Takes the next message of the kinds `which` names out of this thread's
/// queue, or gives none when no such message waits.
pub(crate) fn next(which: PEEK_MESSAGE_REMOVE_TYPE) -> Option<MSG> {
    let mut message = MSG::default();
    // SAFETY: the pointer is to `message`, which the call fills.
    let got = unsafe { PeekMessageW(&raw mut message, None, 0, 0, PM_REMOVE | which) };
    got.as_bool().then_some(message)
}

fn dispatch(message: &MSG) {
    // SAFETY: the message is one `PeekMessageW` filled.
    unsafe { DispatchMessageW(message) };
}

/// Whether `message` asks this thread to end, which closes the question
/// with a no. The request is for the loop around the question's own, so
/// it is put back for that one.
pub(crate) fn quits(message: &MSG) -> bool {
    let quits = message.message == WM_QUIT;
    if quits {
        // SAFETY: the call takes a number and no pointer.
        unsafe { PostQuitMessage(message.wParam.0 as i32) };
    }
    quits
}

/// Shows `question` as plain text with the buttons OK and Cancel, and
/// blocks until a person clicks one, the window is closed, or `wait` has
/// passed. Only a click on OK is a yes.
pub(crate) fn ask(question: &str, wait: Duration) -> Result<Answer, Error> {
    // A zero character would end the text there and hide what follows it.
    let text = question.replace('\0', "\u{fffd}");
    // No longer than a timer of Windows lasts, about 24 days.
    let wait = wait.min(Duration::from_millis(USER_TIMER_MAXIMUM.into()));
    let deadline = Instant::now() + wait;
    // Dropped after the window, which is gone before the next one's turn.
    let _turn = match Turn::take(turn::NAME, deadline)? {
        Ok(turn) => turn,
        Err(unasked) => return Ok(unasked),
    };
    // Nothing an agent drew shows beside it, from its first moment.
    crate::drawn::hide_all();
    let shown = Shown::show(&text).map_err(|why| Error::new(ErrorCode::Io, why))?;
    // SAFETY: the call takes no argument.
    let (since, stamped) = (Instant::now(), unsafe { GetTickCount() });
    let mut pressed = None;
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Ok(Answer::TimedOut);
        }
        if shown.gone() {
            // Something closed the window, which is no yes.
            return Ok(Answer::No);
        }
        if !shown.stays() {
            let why = "the question was no longer on the screen as it was shown, whole and above \
                       the other windows, so it was taken away";
            return Err(Error::new(ErrorCode::Io, why));
        }
        while let Some(message) = next(INPUT) {
            // A stream of input does not hold the question past its deadline.
            if Instant::now() >= deadline {
                return Ok(Answer::TimedOut);
            }
            if quits(&message) {
                return Ok(Answer::No);
            }
            let after = after(stamped, message.time, since.elapsed());
            if let Some(click) = shown.click(&message, after) {
                let verdict = judge(&mut pressed, click);
                #[cfg(test)]
                clicked_tests::note(message.time, stamped, click, verdict);
                if let Verdict::Answers(answer) = verdict {
                    return Ok(answer);
                }
            }
            if message.message == WM_MOUSEMOVE {
                // The pointer is over the window: only then is its shape
                // set, and never for a message that says so (`serve`).
                pointer::arrow();
            }
            dispatch(&message);
        }
        // A press whose release may go to another window is no half of
        // a click: once the pointer is off its button, it is forgotten.
        pressed = pressed.filter(|button| shown.under(*button));
        while let Some(message) = next(PM_QS_POSTMESSAGE | PM_QS_PAINT | PM_QS_SENDMESSAGE) {
            if quits(&message) {
                return Ok(Answer::No);
            }
            dispatch(&message);
            if Instant::now() >= deadline {
                return Ok(Answer::TimedOut);
            }
        }
        let millis = u32::try_from(left.min(TICK).as_millis()).unwrap_or(1);
        // SAFETY: no handle is waited on, only this thread's own queue.
        let woke = unsafe { MsgWaitForMultipleObjectsEx(None, millis, QS_ALLINPUT, MWMO_NONE) };
        if woke == WAIT_FAILED {
            // A question that cannot wait cannot see its deadline.
            let os = windows::core::Error::from_thread();
            return Err(Error::new(
                ErrorCode::Io,
                format!("Windows could not wait for the answer: {}", os.message()),
            ));
        }
    }
}
