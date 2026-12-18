//! The watch for the person's own mouse and keyboard, while a drive batch
//! posts input.
//!
//! Every event offhand posts carries `MARK` (see `input`). Two low-level
//! hooks, one for the keyboard and one for the mouse, see every input event
//! on the desktop on its way to an app. An injected event that carries the
//! mark is offhand's own; any other is the person's, or another program's,
//! which is not told from theirs.
//!
//! **What is kept: one moment.** For an event that is not offhand's, the
//! hook stores the time it was seen, in place of the time before. It never
//! reads which key it was, its scan code, where the pointer was or how far
//! the wheel turned, and nothing of an event is logged, written or sent.
//! Of an event it reads three things: whether Windows marks it as
//! injected, the mark, and its kind (press, release, wheel or move), which
//! says whether it counts. Events are passed on unchanged, and none is held
//! back.
//!
//! The hooks are there only while an `InputWatch` lives: core starts one
//! for a drive batch, and for the moment a resume listens. Not in
//! background mode, not in a dry run, and never for the life of a server.
//! Dropping the watch removes both hooks, and so does the end of its
//! thread, however that comes.
//!
//! While the hooks are there, each event of the person's waits for this
//! process to answer before its app gets it: a switch to the hook thread
//! and back, for a handful of instructions. Windows removes, without a
//! word, a hook that takes longer than `LowLevelHooksTimeout` (at most one
//! second since Windows 10 1709), and the person's input lags by that long
//! once. A watch whose hooks are gone would see nobody, so `posting`
//! checks that the hooks saw what offhand itself just posted.
//!
//! Microsoft documents the injected flag and the extra value for these
//! hooks; it recommends raw input over them, but does not document how
//! raw input reports an injected event or its mark. Another program that
//! posts input with the same mark passes for offhand.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{OnceLock, mpsc};
use std::thread::{self, JoinHandle, sleep};
use std::time::{Duration, Instant};

use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::PersonInput;
use windows::Win32::Foundation::{HINSTANCE, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetMessageW, HC_ACTION, HHOOK, HOOKPROC, KBDLLHOOKSTRUCT, LLKHF_INJECTED,
    LLKHF_UP, LLMHF_INJECTED, MSG, MSLLHOOKSTRUCT, PM_NOREMOVE, PeekMessageW, PostThreadMessageW,
    SetWindowsHookExW, UnhookWindowsHookEx, WH_KEYBOARD_LL, WH_MOUSE_LL, WINDOWS_HOOK_ID,
    WM_LBUTTONUP, WM_MBUTTONUP, WM_MOUSEMOVE, WM_QUIT, WM_RBUTTONUP, WM_USER, WM_XBUTTONUP,
};

/// The value every event offhand posts carries in `dwExtraInfo`: the
/// letters "OFFH". The hooks know offhand's own events by it.
pub(crate) const MARK: usize = 0x4F46_4648;

/// How long `posting` waits for the hooks to see an event offhand posted.
const SEEN_WITHIN: Duration = Duration::from_millis(250);

/// The microseconds from `EPOCH` to the latest event that was not
/// offhand's and counted, plus one. 0 while there was none.
static LATEST: AtomicU64 = AtomicU64::new(0);
/// How many of offhand's own events the hooks have seen.
static OWN: AtomicU64 = AtomicU64::new(0);
/// Whether a move of the pointer counts.
static MOVES: AtomicBool = AtomicBool::new(true);
/// Set while a watch lives: the hooks write to the statics above, so one
/// process has one watch at a time.
static RUNNING: AtomicBool = AtomicBool::new(false);
static EPOCH: OnceLock<Instant> = OnceLock::new();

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
    /// counted or came before the watch, or a move when moves do not count.
    Ignored,
}

/// Judges an event that Windows marks as `injected` or not and that carries
/// `extra`. `moves` says whether a move counts.
pub(crate) const fn judge(injected: bool, extra: usize, kind: Kind, moves: bool) -> Verdict {
    if injected && extra == MARK {
        return Verdict::Own;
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
fn note(verdict: Verdict) {
    match verdict {
        Verdict::Own => {
            OWN.fetch_add(1, Ordering::Relaxed);
        }
        Verdict::Person => {
            let micros = EPOCH.get_or_init(Instant::now).elapsed().as_micros();
            let micros = u64::try_from(micros).unwrap_or(u64::MAX - 1);
            LATEST.store(micros.saturating_add(1), Ordering::Relaxed);
        }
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

/// The thread of a watch: sets both hooks, says through `ready` whether it
/// could, and then takes messages, which is when Windows calls the hooks,
/// until it is told to quit. The hooks are removed when it returns or
/// panics.
fn watch(ready: &mpsc::Sender<Result<u32, windows::core::Error>>) {
    let hooks = Hook::set(WH_KEYBOARD_LL, Some(keyboard))
        .and_then(|keys| Ok((keys, Hook::set(WH_MOUSE_LL, Some(mouse))?)));
    let mut message = MSG::default();
    // SAFETY: `message` is a live `MSG` for the call to fill. A first call
    // like this one makes Windows give the thread a message queue, which
    // the message that ends the watch is posted to.
    _ = unsafe { PeekMessageW(&raw mut message, None, WM_USER, WM_USER, PM_NOREMOVE) };
    // SAFETY: the call takes no argument.
    let thread = unsafe { GetCurrentThreadId() };
    let hooks = match hooks {
        Ok(hooks) => {
            _ = ready.send(Ok(thread));
            hooks
        }
        Err(error) => {
            _ = ready.send(Err(error));
            return;
        }
    };
    // SAFETY: `message` is a live `MSG` for each call to fill. The call
    // returns 0 for the message that ends the watch and -1 for an error.
    while unsafe { GetMessageW(&raw mut message, None, 0, 0) }.0 > 0 {}
    drop(hooks);
}

/// A running watch. Dropping it removes the hooks and ends its thread.
pub(crate) struct InputWatch {
    thread: Option<JoinHandle<()>>,
    /// The thread's id, for the message that ends it.
    id: u32,
    /// Since when it has looked.
    since: Instant,
}

impl InputWatch {
    /// Sets the hooks. `moves` says whether a move of the pointer counts.
    /// `io` when Windows will not set them, or when a watch already runs
    /// in this process.
    pub(crate) fn start(moves: bool) -> Result<Self, Error> {
        let failed = |why: String| {
            Error::new(
                ErrorCode::Io,
                format!("Windows could not start the watch for the person's own input: {why}"),
            )
        };
        if RUNNING.swap(true, Ordering::SeqCst) {
            return Err(failed("one already runs in this process".to_owned()));
        }
        MOVES.store(moves, Ordering::Relaxed);
        LATEST.store(0, Ordering::Relaxed);
        OWN.store(0, Ordering::Relaxed);
        EPOCH.get_or_init(Instant::now);
        let (ready, started) = mpsc::channel();
        let spawned = thread::Builder::new()
            .name("offhand input watch".to_owned())
            .spawn(move || watch(&ready));
        let outcome = match spawned {
            Ok(thread) => match started.recv() {
                Ok(Ok(id)) => {
                    return Ok(Self {
                        thread: Some(thread),
                        id,
                        since: Instant::now(),
                    });
                }
                Ok(Err(error)) => failed(error.message()),
                Err(_) => failed("its thread ended before it began".to_owned()),
            },
            Err(error) => failed(error.to_string()),
        };
        RUNNING.store(false, Ordering::SeqCst);
        Err(outcome)
    }

    /// Since when the watch has looked, and the moment of the latest event
    /// since then that was not offhand's.
    pub(crate) fn seen(&self) -> PersonInput {
        let epoch = *EPOCH.get_or_init(Instant::now);
        let latest = match LATEST.load(Ordering::Relaxed) {
            0 => None,
            micros => Some(epoch + Duration::from_micros(micros - 1)),
        };
        PersonInput {
            since: self.since,
            // An event from before a `forget` that was stored after it.
            latest: latest.filter(|at| *at >= self.since),
        }
    }

    /// Forgets what was seen, and looks from now: what the person did
    /// until now was their answer to a question.
    pub(crate) fn forget(&mut self) {
        LATEST.store(0, Ordering::Relaxed);
        self.since = Instant::now();
    }

    /// Posts input through `post` and checks that the hooks saw an event of
    /// offhand's own go by. `io` when they did not: Windows has removed the
    /// hooks, and the watch would see nobody, or it dropped the input.
    pub(crate) fn posting(&self, post: impl FnOnce() -> Result<(), Error>) -> Result<(), Error> {
        let before = OWN.load(Ordering::Relaxed);
        post()?;
        let deadline = Instant::now() + SEEN_WITHIN;
        while OWN.load(Ordering::Relaxed) == before {
            if Instant::now() > deadline {
                return Err(Error::new(
                    ErrorCode::Io,
                    "the watch for the person's own input did not see the input offhand just \
                     posted: Windows has removed the watch, or has dropped the input, as it does \
                     for a window of a program run as administrator",
                ));
            }
            sleep(Duration::from_millis(1));
        }
        Ok(())
    }
}

impl Drop for InputWatch {
    fn drop(&mut self) {
        // SAFETY: the call takes numbers and no pointer.
        let told = unsafe { PostThreadMessageW(self.id, WM_QUIT, WPARAM(0), LPARAM(0)) };
        if let Some(thread) = self.thread.take() {
            // A thread that could not be told would never end: it is left
            // to itself, and the process's end removes its hooks. Its
            // queue was made before it gave its id, so this does not
            // happen while it runs.
            if told.is_ok() || thread.is_finished() {
                _ = thread.join();
            }
        }
        RUNNING.store(false, Ordering::SeqCst);
    }
}
