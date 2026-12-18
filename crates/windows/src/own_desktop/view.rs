//! The watch window: a small window on the person's desktop that shows the
//! agent's own, so that what a session does there is not done unseen.
//!
//! It takes nothing from the person. It is made without the style that
//! would let it be activated and shown with the flag that does not
//! activate, so it never has the keyboard and is never the window in
//! front; no call here asks for either. It is a tool window, so the task
//! switcher and the taskbar leave it out. It is see-through to the mouse:
//! a click on it lands on whatever is under it, so no click can activate
//! it or be swallowed by it, and it needs no button to close or move it.
//! The price is that the person cannot drag it: `watch.corner` moves it,
//! and `watch.show` or `--no-watch` takes it away.
//!
//! It is in no picture offhand takes: Windows is told to leave it out of
//! every capture of the display, and it is a window of offhand's, which
//! `window_list` lists for nobody. A watch window that cannot be kept out
//! of captures is not made. The person's own screenshots and screen shares
//! leave it out as well. Before Windows 10 version 2004 the same call
//! succeeds and a capture holds a blank rectangle in its place, as the
//! documentation of `SetWindowDisplayAffinity` says; that was not run.
//!
//! A thread started for it makes and serves it, which is on the person's
//! desktop (see `own_desktop`). It looks at the agent's own desktop every
//! `watch.refresh_millis` (see `look`), and between two looks only waits.
//! Dropping the `View` ends the thread, which destroys the window; a
//! process that is killed takes its windows with it.

mod look;
mod place;
#[cfg(test)]
mod place_tests;

use std::cell::RefCell;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::thread::{self, JoinHandle, sleep};
use std::time::{Duration, Instant};

use offhand_core::config::Watch;
use offhand_core::error::{Error, ErrorCode};
use windows::Win32::Foundation::{
    COLORREF, ERROR_CLASS_ALREADY_EXISTS, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    BLACK_BRUSH, BeginPaint, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateFontW, DEFAULT_CHARSET,
    DT_END_ELLIPSIS, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, DeleteObject, DrawTextW, EndPaint,
    FW_NORMAL, FillRect, GetStockObject, HBRUSH, OUT_DEFAULT_PRECIS, PAINTSTRUCT, SelectObject,
    SetBkMode, SetTextColor, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect, GetMessageW,
    HTTRANSPARENT, KillTimer, LWA_ALPHA, MA_NOACTIVATE, MSG, PostThreadMessageW, RegisterClassExW,
    SetLayeredWindowAttributes, SetTimer, SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE,
    WINDOW_EX_STYLE, WM_MOUSEACTIVATE, WM_NCHITTEST, WM_PAINT, WM_QUIT, WM_TIMER, WNDCLASSEXW,
    WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};
use windows::core::{HSTRING, PCWSTR, w};

use self::look::{Look, TITLE};
use super::OwnDesktop;
use crate::platform::WindowsPlatform;

/// The class of the watch window, registered once for the process.
pub(crate) const CLASS: PCWSTR = w!("offhand watch window");
/// How long dropping a `View` waits for its thread to end.
const END_WITHIN: Duration = Duration::from_secs(2);

thread_local! {
    /// What the watch window of this thread says at its top, and the
    /// height of that line in pixels.
    static CAPTION: RefCell<(String, u32)> = const { RefCell::new((String::new(), 0)) };
}

/// The styles that keep the watch window from the person's way: never
/// activated, in no task switcher, see-through to the mouse (which takes
/// the layered style too), and above other windows only when `on_top`.
pub(crate) fn style(on_top: bool) -> WINDOW_EX_STYLE {
    let style = WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_TRANSPARENT;
    if on_top { style | WS_EX_TOPMOST } else { style }
}

/// The watch window's own messages. A click cannot reach a window that is
/// see-through to the mouse; were one to, it would neither activate the
/// window nor stay with it.
unsafe extern "system" fn serve(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // A wildcard is right here: the values are the OS's, not our enum.
    match message {
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_PAINT => {
            paint(window);
            LRESULT(0)
        }
        // SAFETY: the arguments are the ones Windows called this with.
        _ => unsafe { DefWindowProcW(window, message, w, l) },
    }
}

/// Paints the watch window black with its caption at the top. What it
/// shows of the agent's own desktop the compositor draws over that.
fn paint(window: HWND) {
    let (said, caption) = CAPTION.with_borrow(Clone::clone);
    let mut text: Vec<u16> = said.encode_utf16().collect();
    let (mut paint, mut all) = (PAINTSTRUCT::default(), RECT::default());
    // SAFETY: the window is the one Windows asked this thread to paint,
    // and each pointer is to a local the call fills or reads. The font is
    // made here and deleted here, after the context has its own back; the
    // black brush is the system's, which nothing deletes.
    unsafe {
        let dc = BeginPaint(window, &raw mut paint);
        _ = GetClientRect(window, &raw mut all);
        FillRect(dc, &raw const all, HBRUSH(GetStockObject(BLACK_BRUSH).0));
        let height = -(caption as i32 * 3 / 5);
        let font = CreateFontW(
            height,
            0,
            0,
            0,
            FW_NORMAL.0 as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY,
            0,
            w!("Segoe UI"),
        );
        let before = SelectObject(dc, font.into());
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, COLORREF(0x00FF_FFFF));
        let pad = caption as i32 / 3;
        let mut line = RECT {
            left: pad,
            top: 0,
            right: all.right - pad,
            bottom: caption as i32,
        };
        let format = DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX;
        DrawTextW(dc, &mut text, &raw mut line, format);
        SelectObject(dc, before);
        _ = DeleteObject(font.into());
        _ = EndPaint(window, &raw const paint);
    }
}

/// The watch window of the thread that made it, destroyed when dropped.
struct Window(HWND);

impl Window {
    /// Makes the window, hidden and of no size: the first look shows it.
    fn make(on_top: bool) -> windows::core::Result<Self> {
        // SAFETY: no name asks for the module this process was started
        // from, which is loaded for as long as the process runs.
        let instance: HINSTANCE = unsafe { GetModuleHandleW(None) }?.into();
        let class = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(serve),
            hInstance: instance,
            lpszClassName: CLASS,
            ..WNDCLASSEXW::default()
        };
        // SAFETY: the pointer is to `class`, whose strings are constants.
        if unsafe { RegisterClassExW(&raw const class) } == 0 {
            // An earlier watch window of this process registered it.
            let error = windows::core::Error::from_thread();
            if error.code() != ERROR_CLASS_ALREADY_EXISTS.to_hresult() {
                return Err(error);
            }
        }
        // SAFETY: the class is registered and both strings end in a zero
        // and outlive the call; the window has no parent and no menu.
        let window = Self(unsafe {
            CreateWindowExW(
                style(on_top),
                CLASS,
                &HSTRING::from(TITLE),
                WS_POPUP,
                0,
                0,
                0,
                0,
                None,
                None,
                Some(instance),
                None,
            )
        }?);
        // SAFETY: the window was made just above, by this thread. A
        // layered window draws once it has its attributes: opaque here.
        unsafe {
            SetLayeredWindowAttributes(window.0, COLORREF(0), u8::MAX, LWA_ALPHA)?;
            SetWindowDisplayAffinity(window.0, WDA_EXCLUDEFROMCAPTURE)?;
        }
        Ok(window)
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        // SAFETY: the window was made by this thread and goes once, here.
        _ = unsafe { DestroyWindow(self.0) };
    }
}

/// What the thread of a watch window does: makes it, looks at once, which
/// shows it, says through `ready` whether it could, giving its own id, and
/// then looks again each time its timer wakes it, until it is told to end:
/// by the message that ends it, or by `quit`, which it reads at each wake.
fn run(
    (desktop, job): (usize, usize),
    watch: Watch,
    quit: &AtomicBool,
    ready: &mpsc::Sender<Result<u32, String>>,
) {
    let made = Window::make(watch.on_top).and_then(|window| {
        // SAFETY: the call takes numbers, no window and no function to
        // call: Windows posts `WM_TIMER` to the queue of this thread.
        match unsafe { SetTimer(None, 0, watch.refresh_millis, None) } {
            0 => Err(windows::core::Error::from_thread()),
            timer => Ok((window, timer)),
        }
    });
    let (window, timer) = match made {
        Ok(made) => made,
        Err(error) => {
            _ = ready.send(Err(error.message()));
            return;
        }
    };
    let mut look = Look::new(window.0, desktop, job, watch);
    // A look that changed anything gives the caption that is painted next.
    let see = |look: &mut Look| look.again().map(|said| CAPTION.set(said));
    see(&mut look);
    // SAFETY: the call takes no argument.
    _ = ready.send(Ok(unsafe { GetCurrentThreadId() }));
    let mut message = MSG::default();
    while !quit.load(Ordering::SeqCst) {
        // SAFETY: `message` is a live `MSG` for the call to fill.
        let got = unsafe { GetMessageW(&raw mut message, None, 0, 0) };
        // 0 is the message that ends the thread, and -1 an error.
        if got.0 <= 0 {
            break;
        }
        if message.hwnd.is_invalid() && message.message == WM_TIMER {
            see(&mut look);
        } else {
            // SAFETY: the message is the one `GetMessageW` just filled.
            unsafe { DispatchMessageW(&raw const message) };
        }
    }
    // SAFETY: the id came from `SetTimer` with no window, on this thread.
    _ = unsafe { KillTimer(None, timer) };
    // The thumbnails go before the window they are drawn in.
    drop(look);
    drop(window);
}

/// A watch window and the thread that serves it. Dropping it ends both.
pub(crate) struct View {
    thread: Option<JoinHandle<()>>,
    /// The thread's id, for the message that ends it.
    id: u32,
    quit: Arc<AtomicBool>,
}

fn failed(why: &dyn std::fmt::Display) -> Error {
    let message = format!("Windows could not make the watch window: {why}");
    Error::new(ErrorCode::Io, message)
}

impl View {
    /// Shows the windows of `own` to the person as `watch` says. It
    /// returns once the watch window is on their desktop, or with why it
    /// is not.
    fn start(own: &OwnDesktop, watch: &Watch) -> Result<Self, Error> {
        // Handles are numbers any thread may use; this one ends before
        // `own` closes them.
        let handles = (own.desktop.0 as usize, own.job.0 as usize);
        let (watch, quit) = (watch.clone(), Arc::new(AtomicBool::new(false)));
        let (ready, started) = mpsc::channel();
        let told = Arc::clone(&quit);
        let thread = thread::Builder::new()
            .name("offhand watch window".to_owned())
            .spawn(move || run(handles, watch, &told, &ready))
            .map_err(|error| failed(&error))?;
        match started.recv() {
            Ok(Ok(id)) => Ok(Self {
                thread: Some(thread),
                id,
                quit,
            }),
            Ok(Err(why)) => Err(failed(&why)),
            Err(_) => Err(failed(&"its thread ended before it began")),
        }
    }
}

impl Drop for View {
    fn drop(&mut self) {
        // The message wakes the thread at once. When Windows will not
        // take it, `quit` ends the thread at its next look all the same.
        self.quit.store(true, Ordering::SeqCst);
        // SAFETY: the call takes numbers and no pointer.
        _ = unsafe { PostThreadMessageW(self.id, WM_QUIT, WPARAM(0), LPARAM(0)) };
        let Some(thread) = self.thread.take() else {
            return;
        };
        let deadline = Instant::now() + END_WITHIN;
        while !thread.is_finished() && Instant::now() < deadline {
            sleep(Duration::from_millis(1));
        }
        // A thread that lives on is left to the end of the process, which
        // takes its window with it.
        if thread.is_finished() {
            _ = thread.join();
        }
    }
}

impl WindowsPlatform {
    /// Shows the agent's own desktop to the person, in a watch window on
    /// theirs that is never activated, until the platform is dropped. It
    /// is `unsupported` for a platform on the person's desktop and `io`
    /// when Windows will not make the window; the platform works on
    /// either way.
    pub fn show_own_desktop(&mut self, watch: &Watch) -> Result<(), Error> {
        let Some(own) = &mut self.own else {
            return Err(Error::new(
                ErrorCode::Unsupported,
                "this session works on the person's desktop, which they see already",
            ));
        };
        // One at a time: the earlier one ends before the next is made.
        own.view = None;
        own.view = Some(View::start(own, watch)?);
        Ok(())
    }
}
