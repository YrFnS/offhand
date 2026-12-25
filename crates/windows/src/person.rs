//! The watch for the person's own mouse and keyboard, while a batch may
//! post input.
//!
//! Every event offhand posts carries `MARK` (see `input`). Two low-level
//! hooks, one for the keyboard and one for the mouse, see every input event
//! on the desktop on its way to an app. An injected event that carries the
//! mark is offhand's own; any other is the person's, or another program's,
//! which is not told from theirs.
//!
//! **What is kept: one moment and one count.** The hooks write these two
//! and nothing else, and each watch begins with both at nothing:
//!
//! - `LATEST`, the moment of the latest event that was not offhand's and
//!   counted: the time the hook saw it, in place of the time before.
//! - `OWN`, how many of offhand's own events the hooks have seen, by which
//!   `posting` knows that the hooks are still there.
//!
//! Of an event a hook reads three things: whether Windows marks it as
//! injected, the mark, and its kind (press, release, wheel or move), which
//! says whether it counts. It never reads which key it was, its scan code,
//! where the pointer was, how far the wheel turned, which window the event
//! was for or what was typed, and nothing of an event is logged, written
//! or sent. Events are passed on unchanged, and none is held back. Beside
//! the event a hook reads `MOVES`, the setting, `PRESSING`, and `EPOCH`,
//! the moment `LATEST` is measured from, which the first watch sets before
//! its hooks.
//!
//! A line of an auto batch that acts behind can run beside the hooks, and
//! UI Automation can perform its press by a click of its own, which is
//! injected and has no mark (`classic`). So while `pressing` runs, an
//! injected event does not count, another program's included; what the
//! person's own devices send does. A click that comes after it counts, and
//! the session pauses for nothing.
//!
//! The hooks are there only while an `InputWatch` lives: core starts one
//! for a drive batch, for an auto batch once a line takes real input, and
//! for the moment a resume listens. Not in background mode, not in a dry
//! run, and never for the life of a server.
//! They are removed when the watch's thread ends, however that comes, and
//! dropping the watch ends it: `person_thread` says how that is certain.
//!
//! While the hooks are there, each event of the person's waits for this
//! process to answer before its app gets it: a switch to the hook thread
//! and back, for a handful of instructions. That made a key and a move of the
//! pointer 0.06 to 0.17 ms later, the median of 2000 each in three runs of
//! `tests/hook_cost.rs` on Windows Server 2025, and no later with every
//! processor busy. A fast mouse tells of itself once in 1 ms. Windows removes,
//! without a word, a hook that takes longer than `LowLevelHooksTimeout` (at
//! most one second since Windows 10 1709), and the person's input lags by that
//! long once. A watch whose hooks are gone would see nobody, so `posting`
//! checks that the hooks saw what offhand itself just posted.
//!
//! Microsoft documents the injected flag and the extra value for these
//! hooks; it recommends raw input over them, but does not document how
//! raw input reports an injected event or its mark. In those runs it told of
//! every posted event with the mark it had, so it could tell whose an event is.
//! It is not used all the same: it made input 0.1 ms faster at most, and it
//! told of a move only 50 ms after it, in which offhand would post on beside
//! the person. A hook sees an event before its app does. Another program that
//! posts input with the same mark passes for offhand.

use std::cell::Cell;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::PersonInput;
use windows::Win32::Foundation::{HINSTANCE, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, HC_ACTION, HHOOK, HOOKPROC, KBDLLHOOKSTRUCT, LLKHF_INJECTED, LLKHF_UP,
    LLMHF_INJECTED, MSLLHOOKSTRUCT, SetWindowsHookExW, UnhookWindowsHookEx, WH_KEYBOARD_LL,
    WH_MOUSE_LL, WINDOWS_HOOK_ID, WM_LBUTTONUP, WM_MBUTTONUP, WM_MOUSEMOVE, WM_RBUTTONUP,
    WM_XBUTTONUP,
};

use crate::person_thread::{Claim, Thread};

/// The value every event offhand posts carries in `dwExtraInfo`: the
/// letters "OFFH". The hooks know offhand's own events by it.
pub(crate) const MARK: usize = 0x4F46_4648;

/// How long `posting` waits for the hooks to see an event offhand posted, in
/// milliseconds: the setting `drive.seen_millis`, and its default until
/// `see_within` says another. One for the process, as the watch is.
static SEEN_MILLIS: AtomicU64 = AtomicU64::new(250);

/// The microseconds from `EPOCH` to the latest event that was not
/// offhand's and counted, plus one. 0 while there was none.
static LATEST: AtomicU64 = AtomicU64::new(0);
/// How many of offhand's own events the hooks have seen.
static OWN: AtomicU64 = AtomicU64::new(0);
/// Whether a move of the pointer counts.
static MOVES: AtomicBool = AtomicBool::new(true);
/// Whether a press through UI Automation runs.
static PRESSING: AtomicBool = AtomicBool::new(false);
static EPOCH: OnceLock<Instant> = OnceLock::new();

/// The whole microseconds from `EPOCH` to now: the one clock of every
/// moment kept here, so two of them compare with no rounding between them.
fn micros() -> u64 {
    let micros = EPOCH.get_or_init(Instant::now).elapsed().as_micros();
    u64::try_from(micros).unwrap_or(u64::MAX - 1)
}

/// Sets how long a post waits for the hooks to see it.
pub(crate) fn see_within(millis: u32) {
    SEEN_MILLIS.store(u64::from(millis), Ordering::Relaxed);
}

/// The kind of an input event, which is all the hooks read of what the
/// person did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// A key or a button going down, or the wheel turning.
    Act,
    /// A key or a button coming up.
    Release,
    /// The pointer moving.
    Move,
}

/// What one event is to the watch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Verdict {
    /// offhand posted it.
    Own,
    /// The person made it, or another program posted it, and it counts.
    Person,
    /// Not offhand's, and it does not count: a release, whose press was
    /// counted or came before the watch, a move when moves do not count, or
    /// an injected event while a press runs.
    Ignored,
}

/// Runs `press`, a press through UI Automation, whose own click is not the
/// person's. One on a desktop of the agent's own is not `on_persons`: no
/// hook here sees its click, and the switch is one for the whole process,
/// so it would excuse what is injected on the person's desktop meanwhile.
pub(crate) fn pressing<T>(on_persons: bool, press: impl FnOnce() -> T) -> T {
    if !on_persons {
        return press();
    }
    PRESSING.store(true, Ordering::Relaxed);
    let pressed = press();
    PRESSING.store(false, Ordering::Relaxed);
    pressed
}

/// Judges an event that Windows marks as `injected` or not and that carries
/// `extra`. `moves` says whether a move counts.
pub(crate) fn judge(injected: bool, extra: usize, kind: Kind, moves: bool) -> Verdict {
    if injected && extra == MARK {
        return Verdict::Own;
    }
    if injected && PRESSING.load(Ordering::Relaxed) {
        return Verdict::Ignored;
    }
    match kind {
        Kind::Act => Verdict::Person,
        Kind::Release => Verdict::Ignored,
        Kind::Move if moves => Verdict::Person,
        Kind::Move => Verdict::Ignored,
    }
}

/// The kind of the mouse message `message`, as the mouse hook is given it.
pub(crate) const fn mouse_kind(message: u32) -> Kind {
    match message {
        WM_MOUSEMOVE => Kind::Move,
        WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONUP | WM_XBUTTONUP => Kind::Release,
        // A button going down, or either wheel.
        _ => Kind::Act,
    }
}

/// Keeps what a hook saw: a count for offhand's own event, the moment for
/// one that is not.
pub(crate) fn note(verdict: Verdict) {
    match verdict {
        Verdict::Own => {
            OWN.fetch_add(1, Ordering::Relaxed);
        }
        Verdict::Person => LATEST.store(micros().saturating_add(1), Ordering::Relaxed),
        Verdict::Ignored => {}
    }
}

/// The keyboard hook. It reads the flags and the extra value of the event
/// and nothing else of it.
unsafe extern "system" fn keyboard(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        // SAFETY: with `HC_ACTION` Windows passes in `lparam` a pointer to
        // a `KBDLLHOOKSTRUCT` that lives for the length of this call.
        let event = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        let kind = if event.flags.contains(LLKHF_UP) {
            Kind::Release
        } else {
            Kind::Act
        };
        let injected = event.flags.contains(LLKHF_INJECTED);
        let moves = MOVES.load(Ordering::Relaxed);
        note(judge(injected, event.dwExtraInfo, kind, moves));
    }
    // SAFETY: the arguments are the ones Windows gave this hook, passed on
    // unchanged, as a hook must.
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

/// The mouse hook. It reads the flags and the extra value of the event,
/// and which message it is; never the point or the wheel's distance.
unsafe extern "system" fn mouse(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        // SAFETY: with `HC_ACTION` Windows passes in `lparam` a pointer to
        // an `MSLLHOOKSTRUCT` that lives for the length of this call.
        let event = unsafe { &*(lparam.0 as *const MSLLHOOKSTRUCT) };
        let kind = mouse_kind(u32::try_from(wparam.0).unwrap_or(0));
        let injected = event.flags & LLMHF_INJECTED != 0;
        let moves = MOVES.load(Ordering::Relaxed);
        note(judge(injected, event.dwExtraInfo, kind, moves));
    }
    // SAFETY: as in `keyboard`.
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

/// One installed hook, removed when this is dropped.
struct Hook(HHOOK);

impl Hook {
    fn set(kind: WINDOWS_HOOK_ID, hook: HOOKPROC) -> windows::core::Result<Self> {
        // SAFETY: the call takes no pointer but the module's handle.
        let module = unsafe { GetModuleHandleW(None) }?;
        // SAFETY: `hook` is a function of this module with the signature
        // of a hook procedure, and it stays loaded as long as the process.
        unsafe { SetWindowsHookExW(kind, hook, Some(HINSTANCE(module.0)), 0) }.map(Self)
    }
}

impl Drop for Hook {
    fn drop(&mut self) {
        // SAFETY: the handle came from `SetWindowsHookExW` on this thread
        // and is removed once, here. Nothing can be done if Windows will
        // not remove it; it removes the hooks of a thread that ends.
        _ = unsafe { UnhookWindowsHookEx(self.0) };
    }
}

/// Both hooks of a watch.
fn hooks() -> windows::core::Result<(Hook, Hook)> {
    let keys = Hook::set(WH_KEYBOARD_LL, Some(keyboard))?;
    Ok((keys, Hook::set(WH_MOUSE_LL, Some(mouse))?))
}

/// A running watch. Dropping it ends its thread, and with it the hooks.
pub(crate) struct InputWatch {
    /// The thread that holds the hooks, kept for its drop.
    _thread: Thread,
    /// Since when it has looked, in `micros`.
    since: u64,
    /// Whether the hooks missed an event offhand posted.
    blind: Cell<bool>,
}

impl InputWatch {
    /// Sets the hooks. `moves` says whether a move of the pointer counts.
    /// `io` when Windows will not set them, and while a watch runs in this
    /// process or the thread of an earlier one has not ended.
    pub(crate) fn start(moves: bool) -> Result<Self, Error> {
        Self::begin(moves, hooks)
    }

    /// `start`, with `set` to set the hooks: a test has no desktop to hook.
    pub(crate) fn begin<H: 'static>(
        moves: bool,
        set: fn() -> windows::core::Result<H>,
    ) -> Result<Self, Error> {
        let failed = |why: &str| {
            Error::new(
                ErrorCode::Io,
                format!("Windows could not start the watch for the person's own input: {why}"),
            )
        };
        let Some(claim) = Claim::take() else {
            return Err(failed(
                "one already runs in this process, or the thread of an earlier one has not ended",
            ));
        };
        MOVES.store(moves, Ordering::Relaxed);
        LATEST.store(0, Ordering::Relaxed);
        OWN.store(0, Ordering::Relaxed);
        // Before the hooks are set, so that no hook is the one to set it.
        EPOCH.get_or_init(Instant::now);
        let thread = Thread::start(claim, set).map_err(|why| failed(&why))?;
        Ok(Self {
            _thread: thread,
            since: micros(),
            blind: Cell::new(false),
        })
    }

    /// Since when the watch has looked, the moment of the latest event since
    /// then that was not offhand's, and whether `posting` found it blind.
    pub(crate) fn seen(&self) -> PersonInput {
        let epoch = *EPOCH.get_or_init(Instant::now);
        let at = |micros| epoch + Duration::from_micros(micros);
        // `LATEST` holds the moment plus one. `forget` leaves it be, so it
        // can be from before `since`.
        let latest = LATEST.load(Ordering::Relaxed).checked_sub(1);
        PersonInput {
            since: at(self.since),
            latest: latest.filter(|latest| *latest >= self.since).map(at),
            blind: self.blind.get(),
        }
    }

    /// Looks from now: what the person did until now was their answer to a
    /// question. It is one step and writes nothing the hooks write, so no
    /// event falls between two steps and is lost; and `since` is on the
    /// hooks' clock, so an event stamped at or after it always counts, one
    /// in the very microsecond of this call included.
    pub(crate) fn forget(&mut self) {
        self.since = micros();
    }

    /// Posts input through `post` and checks that the hooks saw an event of
    /// offhand's own go by. `io` when they did not: Windows has removed the
    /// hooks, and the watch would see nobody, or it dropped the input. `seen`
    /// says so from then on, which pauses the session.
    pub(crate) fn posting(&self, post: impl FnOnce() -> Result<(), Error>) -> Result<(), Error> {
        let before = OWN.load(Ordering::Relaxed);
        post()?;
        let millis = SEEN_MILLIS.load(Ordering::Relaxed);
        let deadline = Instant::now() + Duration::from_millis(millis);
        while OWN.load(Ordering::Relaxed) == before {
            if Instant::now() > deadline {
                self.blind.set(true);
                return Err(Error::new(
                    ErrorCode::Io,
                    format!(
                        "the watch for the person's own input did not see the input offhand just \
                         posted within {millis} ms (drive.seen_millis): Windows has removed the \
                         watch, or has dropped the input, as it does for a window of a program \
                         run as administrator, or this computer is busy and needs longer"
                    ),
                ));
            }
            sleep(Duration::from_millis(1));
        }
        Ok(())
    }
}
