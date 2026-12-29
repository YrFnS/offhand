//! A call that may not return while its app shows a modal box. UI
//! Automation's `SetValue` on a Win32 text field waits for the app's change
//! handler, and so do `Toggle`, `Select` and `Expand` on a WPF control: a
//! handler that opens a box keeps the call until the reader's timeout, which
//! then reads as a failure of what was done. So a call to an element's app
//! runs on a thread of its own, and the wait ends once the box is there.
//!
//! The box is told by the window: it takes no input, and a window it owns
//! does and answers. A menu that is open is a window of its own, and the box
//! that one of its items opens is in front of the window that owns the menu.
//! A box with no owner is told by its thread: it came up since the call, and
//! takes input while the window, of the same thread, does not. An app that
//! answers a call with a box that says no is told as done as well: that box
//! is what the next look at the window shows.
//!
//! UI Automation gives a call on an element the time that was set when the
//! element was read, and not the time set when the call is made: an element
//! out of a read of a whole window has that read's longer time (`tree::long`),
//! and so has what is read again from it. So the wait for a call of UI
//! Automation's ends here after the reader's timeout, as one that timed out.
//! The first request of a read of one such element is waited for the same
//! way (`asked`), with no look for a box: a read opens none.
//!
//! A call that says done only as its time ends was not answered either: a
//! step of a scroll of a window, whose bar Windows answers for, said done
//! after 3.0 s at a limit of 3 s, with its app busy for 12 s. The reader's
//! timeout is the time set for UI Automation as well (`TreeReader::new`).
//! So done stands only from a call that left `MARGIN` of its time.
//!
//! The call left behind is not cancelled. UI Automation's timeout ends it,
//! or the box being closed; its thread then lets go of the pattern, of COM
//! and of itself. A process that exits first takes the thread with it: what
//! was asked had reached the app, which is what brought the box up.

use std::iter::successors;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{E_FAIL, HWND, LPARAM, WPARAM};
use windows::Win32::System::StationsAndDesktops::{GetThreadDesktop, HDESK, SetThreadDesktop};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Accessibility::{
    IUIAutomationElement, IUIAutomationExpandCollapsePattern, IUIAutomationInvokePattern,
    IUIAutomationRangeValuePattern, IUIAutomationScrollPattern, IUIAutomationSelectionItemPattern,
    IUIAutomationTogglePattern, IUIAutomationValuePattern, UIA_E_TIMEOUT,
};
use windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
use windows::Win32::UI::WindowsAndMessaging::{
    GW_ENABLEDPOPUP, GW_OWNER, GetWindow, SMTO_ABORTIFHUNG, SMTO_BLOCK, SendMessageTimeoutW,
    WM_NULL,
};
use windows::core::{Error, HRESULT, Interface, Result};

use crate::com::{self, ComApartment};
use crate::window_list;

/// How many windows are looked at for a box: one and its owners.
const OWNERS: usize = 8;

/// How long each wait for the call is, between two looks for a box.
const LOOK: Duration = Duration::from_millis(10);

/// How long an app that shows a box may still take to say that it refused
/// the call: the box may have come up by itself, at the same moment.
const REFUSAL: Duration = Duration::from_millis(200);

/// How much of its time a call must leave for its word that it was done to
/// stand: with less left, UI Automation may have ended it and not the app.
/// The wait's time begins before the call's, so the call's can only end
/// early by what Windows cuts off a wait, which it counts in ticks of its
/// clock: 15.6 ms at the most, and this is two.
const MARGIN: Duration = Duration::from_millis(32);

/// What a call that reaches the app is made on: a pattern, or the element
/// itself, which takes the focus.
pub(crate) trait Pattern: Interface {}
impl Pattern for IUIAutomationElement {}
impl Pattern for IUIAutomationScrollPattern {}
impl Pattern for IUIAutomationInvokePattern {}
impl Pattern for IUIAutomationTogglePattern {}
impl Pattern for IUIAutomationSelectionItemPattern {}
impl Pattern for IUIAutomationExpandCollapsePattern {}
impl Pattern for IUIAutomationValuePattern {}
impl Pattern for IUIAutomationRangeValuePattern {}

/// The window an element is in, and how long its app has for one call of
/// UI Automation's: no time for a call that bounds each of its own steps.
pub(crate) type App = (HWND, Option<Duration>);

/// COM objects on their way to the thread that calls them, or what such a
/// call answered on its way back.
struct Sent<T>(T);

// SAFETY: `run` and `asked` send one only from a thread in the multithreaded
// apartment, and only to a thread that joins the same one or back from it,
// where any of its threads may call the objects.
unsafe impl<T> Send for Sent<T> {}

impl<T> Sent<T> {
    fn take(self) -> T {
        self.0
    }
}

/// The modal box in front of `window`: a window it owns that takes input
/// while it takes none itself.
pub(crate) fn in_front_of(window: HWND) -> Option<HWND> {
    // SAFETY: a handle that names no window makes each call return nothing.
    let (enabled, popup) = unsafe {
        (
            IsWindowEnabled(window).as_bool(),
            GetWindow(window, GW_ENABLEDPOPUP).unwrap_or_default(),
        )
    };
    let is_box = !enabled && !popup.is_invalid() && popup != window && window_list::shown(popup);
    is_box.then_some(popup)
}

/// True while a modal box that answers is in front of `window`.
pub(crate) fn modal(window: HWND) -> bool {
    in_front_of(window).is_some_and(answers)
}

/// Whether the thread of `popup` takes messages now. While an app is still
/// busy with a box it has just shown, a call that came after the box has
/// been neither done nor refused: 4 of 60 were told as done and were not.
pub(crate) fn answers(popup: HWND) -> bool {
    let (nothing, flags) = ((WPARAM(0), LPARAM(0)), SMTO_ABORTIFHUNG | SMTO_BLOCK);
    let most = LOOK.as_millis() as u32;
    // SAFETY: the message asks for nothing, and no result is asked for.
    let answer =
        unsafe { SendMessageTimeoutW(popup, WM_NULL, nothing.0, nothing.1, flags, most, None) };
    answer.0 != 0
}

/// Whether UI Automation gave up on the app: the call may have been done.
pub(crate) fn timed_out(error: &Error) -> bool {
    error.code() == HRESULT(UIA_E_TIMEOUT as i32)
}

/// Waits for what `done` brings, for `most` when there is one: a call that
/// has said nothing by then has timed out, and so has one that says done
/// with less than `MARGIN` of that time left. A box that `blocked` sees
/// meanwhile is the app's answer to a call that says nothing for `REFUSAL`
/// more, or that timed out, so that call ends as done. Anything else the
/// call said stands, and a call whose thread ended and said nothing has
/// failed.
pub(crate) fn wait(
    done: &Receiver<Result<()>>,
    most: Option<Duration>,
    blocked: impl Fn() -> bool,
) -> Result<()> {
    let until = most.map(|most| Instant::now() + most);
    let late = |margin| until.is_some_and(|until| Instant::now() + margin >= until);
    let timeout = || Err(HRESULT(UIA_E_TIMEOUT as i32).into());
    let mut boxed = false;
    let said = loop {
        match done.recv_timeout(if boxed { REFUSAL } else { LOOK }) {
            Ok(Ok(())) if late(MARGIN) => break timeout(),
            Ok(said) => break said,
            Err(RecvTimeoutError::Timeout) if boxed => return Ok(()),
            Err(RecvTimeoutError::Timeout) => boxed = blocked(),
            Err(RecvTimeoutError::Disconnected) => return Err(E_FAIL.into()),
        }
        if !boxed && late(Duration::ZERO) {
            break timeout();
        }
    };
    said.or_else(|error| {
        if timed_out(&error) && (boxed || blocked()) {
            Ok(())
        } else {
            Err(error)
        }
    })
}

/// Makes `call` on `pattern`, of an element in `window`, and returns once it
/// does, once it has brought up a modal box, or after `most`. A window that
/// was disabled before the call shows nothing by being so, and the call is
/// waited out for as long.
pub(crate) fn run<T: Pattern + 'static>(
    (window, most): App,
    pattern: T,
    call: impl FnOnce(&T) -> Result<()> + Send + 'static,
) -> Result<()> {
    // From any other apartment the pattern may not go to another thread, so
    // the call is waited out there, for as long as UI Automation waits.
    if !com::multithreaded() {
        return call(&pattern);
    }
    let pattern = Sent(pattern);
    apart(window, most, move || {
        let pattern = pattern.take();
        call(&pattern)
    })
}

/// The same for a `call` that needs no pattern. One that bounds each of its
/// own steps has no `most`.
pub(crate) fn apart(
    window: HWND,
    most: Option<Duration>,
    call: impl FnOnce() -> Result<()> + Send + 'static,
) -> Result<()> {
    // SAFETY: the call takes a handle by value and fails for one that names
    // no window, as it does for a window with no owner.
    let owner = |at: &HWND| unsafe { GetWindow(*at, GW_OWNER) }.ok();
    // SAFETY: the call takes a handle by value.
    let enabled = |at: &HWND| unsafe { IsWindowEnabled(*at) }.as_bool();
    let windows = successors(Some(window), owner).take(OWNERS);
    let windows: Vec<HWND> = windows.filter(enabled).collect();
    // The last, since a menu is gone once an item of it is chosen.
    let last = windows.last().copied().unwrap_or_default();
    let before = window_list::beside(last);
    // Before the call is out: its own time then ends after the wait's.
    let began = Instant::now();
    let done = start(call)?;
    let new = |at: &HWND| !before.contains(at) && enabled(at) && answers(*at);
    let unowned = || !enabled(&last) && window_list::beside(last).iter().any(new);
    let most = most.map(|most| most.saturating_sub(began.elapsed()));
    wait(&done, most, || {
        windows.iter().any(|window| modal(*window)) || unowned()
    })
}

/// What `ask` answers of the COM objects `of`, asked on a thread of its own
/// and waited for no longer than `most`: a read, which brings up no box. One
/// that says nothing by then has timed out, and is left as a call is. From
/// any other apartment it is asked here, and has UI Automation's time.
pub(crate) fn asked<O: 'static, T: 'static>(
    most: Duration,
    of: O,
    ask: impl FnOnce(&O) -> Result<T> + Send + 'static,
) -> Result<T> {
    if !com::multithreaded() {
        return ask(&of);
    }
    let of = Sent(of);
    let done = start(move || ask(&of.take()).map(Sent))?;
    match done.recv_timeout(most) {
        Ok(said) => said.map(Sent::take),
        Err(RecvTimeoutError::Timeout) => Err(HRESULT(UIA_E_TIMEOUT as i32).into()),
        Err(RecvTimeoutError::Disconnected) => Err(E_FAIL.into()),
    }
}

/// Starts `call` on a thread of its own, and gives where its answer comes.
fn start<T: Send + 'static>(
    call: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<Receiver<Result<T>>> {
    // SAFETY: the first call takes no argument and the second the id it gave.
    let desktop = unsafe { GetThreadDesktop(GetCurrentThreadId()) }?;
    let desktop = desktop.0 as usize;
    let (said, done) = mpsc::channel();
    let spawned = thread::Builder::new()
        .name("offhand act".to_owned())
        .spawn(move || {
            let result = (|| {
                // A new thread is on the person's desktop: it goes to the
                // one the caller is on, the agent's own or the same.
                // SAFETY: the caller's thread keeps this handle open while
                // it waits, and this thread has no window or hook yet.
                unsafe { SetThreadDesktop(HDESK(desktop as *mut _)) }?;
                let _apartment = ComApartment::new()?;
                call()
            })();
            // Nobody listens once the wait has ended.
            _ = said.send(result);
        });
    spawned.map(|_| done).map_err(|_| E_FAIL.into())
}
