//! What offhand draws over the person's desktop (`Platform::draw`): frames,
//! signs and lines of text, all in one window.
//!
//! The window is as the watch window is (`own_desktop::view::style`): never
//! activated, in no task switcher and see-through to the mouse, so a click
//! goes to what is under it; and Windows leaves it out of every capture of the
//! display. One that cannot be kept out of captures is not made. It is cut to
//! what is drawn (its region), so all the rest shows as it was.
//!
//! A thread of its own makes and serves it, since a window has to answer what
//! Windows and other programs send to every window. Dropping `Drawn` ends the
//! thread, and a process that is killed takes its windows with it.
//!
//! A timer of the window, which that thread serves, has it look every
//! `layer::LOOK`. So what of a drawing goes by itself (`Brief`) goes when its
//! time is over, whatever the thread that drew it does then; and nothing of it
//! shows while a question of any offhand has its turn (`layer`).
//!
//! A question does not wait for that look. Before it shows, it hides the
//! window of every drawing on the desktop itself, of whichever offhand
//! (`hide_all`), and the look of each shows its own again once no question
//! has the turn.

#[cfg(test)]
mod agent_tests;
#[cfg(test)]
mod asked_tests;
mod layer;
#[cfg(test)]
mod layer_tests;
#[cfg(test)]
mod live_tests;
mod paint;
mod shape;
#[cfg(test)]
mod shape_tests;

use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use self::layer::{LOOK, Layer};

use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::Drawing;
use windows::Win32::Foundation::{
    COLORREF, ERROR_CLASS_ALREADY_EXISTS, HINSTANCE, HWND, LPARAM, LRESULT, WPARAM,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClassNameW,
    GetLayeredWindowAttributes, GetMessageW, HTTRANSPARENT, LWA_ALPHA, MA_NOACTIVATE, MSG,
    PM_NOREMOVE, PeekMessageW, PostThreadMessageW, RegisterClassExW, SetLayeredWindowAttributes,
    SetTimer, SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE, WM_APP, WM_CLOSE, WM_MOUSEACTIVATE,
    WM_NCHITTEST, WM_PAINT, WM_QUIT, WM_TIMER, WNDCLASSEXW, WS_POPUP,
};
use windows::core::{PCWSTR, Result as Asked, w};

use crate::own_desktop::view_style;

const CLASS: PCWSTR = w!("offhand drawing");
/// Tells the thread that an order waits.
const ORDER: u32 = WM_APP;
/// How long a drawing may take, and the end of the thread.
const WITHIN: Duration = Duration::from_secs(2);
/// The timer of the window that has it look.
const LOOKS: usize = 1;

/// Sets how much of `window` shows through what is under it: all of it for 0,
/// none for the most. No message is sent for it, so it waits for no thread.
fn fade(window: HWND, to: u8) {
    // SAFETY: the call takes the handle by value, and numbers.
    _ = unsafe { SetLayeredWindowAttributes(window, COLORREF(0), to, LWA_ALPHA) };
}

/// Hides the window of every drawing on the desktop of this thread, of this
/// offhand and of any other, for a question that is about to be shown: so
/// nothing an agent drew shows beside it from its first moment, whatever the
/// thread of a drawing does then, and one that is stopped too. The thread of
/// each shows its own again at its first look with no question (`asked`).
///
/// A window Windows does not let this program change stays for its own
/// thread to take away: that of an offhand that runs as administrator, where
/// this one does not. The question is shown all the same.
pub(crate) fn hide_all() {
    // Listed once, before any is changed: a window that is put above another
    // meanwhile is in the list all the same.
    for window in crate::window_list::top_level(None).unwrap_or_default() {
        let mut class = [0_u16; 32];
        // SAFETY: the call writes only inside the slice it is given.
        let length = unsafe { GetClassNameW(window, &mut class) };
        let class = &class[..usize::try_from(length).unwrap_or(0)];
        // SAFETY: the class's name is a constant that ends in a zero.
        if class == unsafe { CLASS.as_wide() } {
            fade(window, 0);
        }
    }
}

/// Whether a question has its turn now. Where none has, `window` is shown
/// again first if one that had its turn before hid it (`hide_all`).
fn asked(window: HWND) -> bool {
    let asked = crate::dialog::asked();
    let mut through = u8::MAX;
    // SAFETY: the pointer is to `through`, which the call fills.
    let read = unsafe { GetLayeredWindowAttributes(window, None, Some(&raw mut through), None) };
    if asked || read.is_err() || through == u8::MAX {
        return asked;
    }
    fade(window, u8::MAX);
    // One that took its turn meanwhile hid the window before this showed it.
    crate::dialog::asked()
}

/// A drawing, and where what became of it is said.
type Order = (Drawing, Sender<Result<(), String>>);

/// The window's own messages. A request to close it, which any program can
/// post, is not obeyed.
unsafe extern "system" fn serve(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // A wildcard is right here: the values are the OS's, not our enum.
    match message {
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_CLOSE => LRESULT(0),
        WM_PAINT => {
            paint::paint(window);
            LRESULT(0)
        }
        // SAFETY: the arguments are the ones Windows called this with.
        _ => unsafe { DefWindowProcW(window, message, w, l) },
    }
}

/// The window of the thread that made it, destroyed when dropped.
struct Window(HWND);

impl Window {
    /// Makes the window, hidden and of no size, with the timer it looks by.
    /// One that cannot look is not made: nothing would end what goes by
    /// itself, or take the drawing away for a question.
    fn make() -> Asked<Self> {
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
            // An earlier one of this process registered it.
            let error = windows::core::Error::from_thread();
            if error.code() != ERROR_CLASS_ALREADY_EXISTS.to_hresult() {
                return Err(error);
            }
        }
        let (style, name) = (view_style(true), w!("offhand"));
        // SAFETY: the class is registered, and both strings are constants;
        // the window has no parent and no menu.
        let window = Self(unsafe {
            CreateWindowExW(
                style,
                CLASS,
                name,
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
        // SAFETY: the window was made just above, by this thread. A layered
        // window draws once it has its attributes: opaque here. The timer has
        // no procedure, so its message comes to this thread's queue, and it
        // goes with the window.
        unsafe {
            SetLayeredWindowAttributes(window.0, COLORREF(0), u8::MAX, LWA_ALPHA)?;
            SetWindowDisplayAffinity(window.0, WDA_EXCLUDEFROMCAPTURE)?;
            if SetTimer(Some(window.0), LOOKS, LOOK.as_millis() as u32, None) == 0 {
                return Err(windows::core::Error::from_thread());
            }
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

/// What the thread does: makes the window, says its own id, and then draws
/// what it is given and serves the window until it is told to end.
fn run(orders: &Receiver<Order>, ready: &Sender<Result<u32, String>>) {
    let mut message = MSG::default();
    // SAFETY: `message` is a live `MSG`. The look makes the queue of this
    // thread, which nothing could be posted to before.
    _ = unsafe { PeekMessageW(&raw mut message, None, 0, 0, PM_NOREMOVE) };
    let window = match Window::make() {
        Ok(window) => window,
        Err(error) => {
            _ = ready.send(Err(error.message()));
            return;
        }
    };
    // SAFETY: the call takes no argument.
    _ = ready.send(Ok(unsafe { GetCurrentThreadId() }));
    let mut layer = Layer::default();
    loop {
        // SAFETY: `message` is a live `MSG` for the call to fill.
        let got = unsafe { GetMessageW(&raw mut message, None, 0, 0) };
        // 0 is the message that ends the thread, and -1 an error.
        if got.0 <= 0 {
            return;
        }
        if message.hwnd.is_invalid() && message.message == ORDER {
            while let Ok((drawing, done)) = orders.try_recv() {
                // Nothing of it while a question has its turn: the window
                // shows it once that is over.
                let shows = layer.takes(&drawing, crate::dialog::asked(), Instant::now());
                let drawn = shape::show(window.0, &shows);
                _ = done.send(drawn.map_err(|error| error.message()));
            }
            continue;
        }
        if message.hwnd == window.0 && message.message == WM_TIMER {
            let shows = layer.looks(asked(window.0), Instant::now());
            if let Some(shows) = shows {
                _ = shape::show(window.0, &shows);
            }
            continue;
        }
        // SAFETY: the message is the one `GetMessageW` just filled.
        unsafe { DispatchMessageW(&raw const message) };
    }
}

/// The window and the thread that serves it.
pub(crate) struct Drawn {
    thread: Option<JoinHandle<()>>,
    /// The thread's id, for the messages it is sent.
    id: u32,
    orders: Sender<Order>,
    /// What it was last given to draw, and when.
    last: Option<(Drawing, Instant)>,
}

fn failed(why: &str) -> Error {
    let message = format!("Windows could not draw over the desktop: {why}");
    Error::new(ErrorCode::Io, message)
}

impl Drawn {
    pub(crate) fn new() -> Result<Self, Error> {
        let (orders, given) = mpsc::channel();
        let (ready, started) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("offhand drawing".to_owned())
            .spawn(move || run(&given, &ready))
            .map_err(|error| failed(&error.to_string()))?;
        let id = started.recv_timeout(WITHIN);
        let id = id.map_err(|_| failed("its window was not made in time"))?;
        Ok(Self {
            thread: Some(thread),
            id: id.map_err(|why| failed(&why))?,
            orders,
            last: None,
        })
    }

    /// Draws `drawing` in the place of the one before, and returns once the
    /// window has it.
    pub(crate) fn draw(&mut self, drawing: &Drawing) -> Result<(), Error> {
        self.last = Some((drawing.clone(), Instant::now()));
        let (done, told) = mpsc::channel();
        let ended = |_| failed("its thread ended");
        self.orders.send((drawing.clone(), done)).map_err(ended)?;
        // SAFETY: the call takes numbers and no pointer.
        unsafe { PostThreadMessageW(self.id, ORDER, WPARAM(0), LPARAM(0)) }
            .map_err(|error| failed(&error.message()))?;
        let drawn = told.recv_timeout(WITHIN);
        let drawn = drawn.map_err(|_| failed("it was not drawn in time"))?;
        drawn.map_err(|why| failed(&why))
    }
}

impl Drawn {
    /// Ends it, window and all, and gives what it was last given to draw.
    pub(crate) fn last(mut self) -> Option<(Drawing, Instant)> {
        self.last.take()
    }
}

impl Drop for Drawn {
    fn drop(&mut self) {
        // SAFETY: the call takes numbers and no pointer.
        let asked = unsafe { PostThreadMessageW(self.id, WM_QUIT, WPARAM(0), LPARAM(0)) };
        // One that cannot be told is left to the end of the process.
        if let (Ok(()), Some(thread)) = (asked, self.thread.take()) {
            _ = thread.join();
        }
    }
}
