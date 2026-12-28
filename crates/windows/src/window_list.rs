//! The top-level windows a person could switch to.

use std::sync::OnceLock;

use offhand_core::perception::Bounds;
use offhand_core::platform::{Window, WindowHandle};
use windows::Win32::Foundation::{
    CloseHandle, ERROR_SUCCESS, FILETIME, HANDLE, HWND, LPARAM, POINT, RECT, SetLastError,
};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::System::StationsAndDesktops::{EnumDesktopWindows, HDESK};
use windows::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    QueryFullProcessImageNameW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumThreadWindows, EnumWindows, GA_ROOT, GA_ROOTOWNER, GW_OWNER, GWL_EXSTYLE, GetAncestor,
    GetClassNameW, GetForegroundWindow, GetShellWindow, GetWindow, GetWindowLongW, GetWindowRect,
    GetWindowTextW, GetWindowThreadProcessId, IsWindow, IsWindowVisible, WINDOW_EX_STYLE,
    WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WindowFromPoint,
};
use windows::core::{BOOL, PWSTR, Result};

use crate::listed::{Owner, Seen};
use crate::mapping;

/// The class of a dialog of Windows, a message box among them.
const DIALOG: &str = "#32770";

/// The longest path Windows allows, in UTF-16 units.
const PATH_UNITS: usize = 32_768;

/// The most UTF-16 units of a title that are read. Windows sets no bound, and
/// an app that names its window with megabytes would have each listing copy
/// them.
const TITLE_UNITS: usize = 65_536;

/// The windows the task switcher would offer, front to back, without
/// offhand's own, each with what Windows says of the process that made it.
/// None of these calls waits on the app that owns a window, so a hung app
/// cannot stall it. They are the windows of `desktop`, or with none those
/// of the desktop the calling thread is on, which is the person's.
pub(crate) fn list(desktop: Option<HDESK>) -> Result<Vec<(Window, Seen)>> {
    let made = made(desktop)?.into_iter();
    Ok(made.map(|(window, maker)| (window, maker.seen())).collect())
}

/// The windows `list` gives, each with the process that made it as it was
/// read for the listing: its id is there even when Windows will not open it.
pub(crate) fn made(desktop: Option<HDESK>) -> Result<Vec<(Window, Maker)>> {
    // `maker` opens the window's process, so it comes last.
    let found: Vec<(HWND, Maker)> = top_level(desktop)?
        .into_iter()
        .filter(|&hwnd| shown(hwnd) && in_switcher(extended_style(hwnd), owned(hwnd)))
        .map(|hwnd| (hwnd, maker(hwnd)))
        .filter(|(hwnd, maker)| !maker.ours() && !asks(*hwnd))
        .collect();

    // SAFETY: the call takes no argument.
    let foreground = unsafe { GetForegroundWindow() };
    // A dialog is not listed; while it has the keyboard, its owner counts.
    let focused = if found.iter().any(|&(hwnd, _)| hwnd == foreground) {
        foreground
    } else {
        // SAFETY: a handle that names no window makes the call return null.
        unsafe { GetAncestor(foreground, GA_ROOTOWNER) }
    };

    Ok(found
        .into_iter()
        .map(|(hwnd, maker)| {
            let window = Window {
                handle: WindowHandle(hwnd.0 as usize as u64),
                app: maker.app(),
                title: title(hwnd),
                bounds: bounds(hwnd),
                focused: hwnd == focused,
            };
            (window, maker)
        })
        .collect())
}

/// True while `hwnd` names a window.
pub(crate) fn exists(hwnd: HWND) -> bool {
    // SAFETY: the call accepts any value and only answers whether it is a window.
    unsafe { IsWindow(Some(hwnd)) }.as_bool()
}

/// The process that made a window, as Windows reports it at one moment
/// and from one opening of that process.
pub(crate) struct Maker {
    /// Its id, or zero for a handle that names no window.
    pub(crate) process: u32,
    /// When it started, or nothing when Windows will not open it.
    started: Option<u64>,
    /// The full path of its program, or nothing when Windows will not say
    /// which it is.
    path: Option<String>,
}

impl Maker {
    pub(crate) fn seen(&self) -> Seen {
        match (self.process, self.started) {
            (0, _) => Seen::Gone,
            (_, None) => Seen::Unopened,
            (process, Some(started)) => Seen::Owned(Owner { process, started }),
        }
    }

    /// True for a window of offhand: one of this process, such as the
    /// question `dialog` shows, or of any process that runs a program with
    /// the file name of this one, wherever on disk, because one caller may
    /// run several offhands. offhand lists, reads and acts on none of
    /// them, so that only the person at the machine can answer a question.
    /// A process whose program Windows will not name is not offhand's.
    pub(crate) fn ours(&self) -> bool {
        static OWN: OnceLock<Option<String>> = OnceLock::new();
        if self.process == std::process::id() {
            return true;
        }
        let own = OWN.get_or_init(|| {
            let path = std::env::current_exe().ok()?;
            Some(path.to_string_lossy().into_owned())
        });
        let both = own.as_deref().zip(self.path.as_deref());
        both.is_some_and(|(own, theirs)| mapping::same_program(own, theirs))
    }

    /// The program's file name without its extension, or nothing when
    /// Windows will not say which program it is.
    fn app(&self) -> String {
        let path = self.path.as_deref();
        path.map_or_else(String::new, mapping::app_name)
    }
}

/// Whether `hwnd` is a question of offhand, whatever program shows it: one
/// that offhand was built into as a library has a file name of its own, so
/// `Maker::ours` does not know it in another process. The window is known
/// by its class and by its whole title: the class of `dialog`, or the one
/// Windows gives a dialog, in which an older offhand asked. A window of
/// another app with that class and title is taken for one too, and then
/// nobody but the person presses it.
pub(crate) fn asks(hwnd: HWND) -> bool {
    let mut class = [0_u16; 32];
    // SAFETY: the call writes only inside the slice it is given.
    let length = unsafe { GetClassNameW(hwnd, &mut class) };
    let class = String::from_utf16_lossy(&class[..usize::try_from(length).unwrap_or(0)]);
    // SAFETY: the class's name is a constant that ends in a zero.
    let question = unsafe { crate::dialog::CLASS.to_string() }.unwrap_or_default();
    (class == question || class == DIALOG) && title(hwnd) == crate::dialog::TITLE
}

/// The process that made the window `hwnd`.
pub(crate) fn maker(hwnd: HWND) -> Maker {
    let process = process(hwnd);
    // SAFETY: the call takes no pointer; an id that names no process fails.
    let opened = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process) };
    let Ok(handle) = opened else {
        return Maker {
            process,
            started: None,
            path: None,
        };
    };
    // A process that ended between the two calls above may have left its
    // id to the one that was opened. No id changes hands while a handle to
    // its process is open, so a window that still reports the id was made
    // by the process opened; otherwise the window is gone.
    let still = self::process(hwnd) == process;
    let read = Maker {
        process: if still { process } else { 0 },
        started: started(handle),
        path: image_path(handle),
    };
    // SAFETY: `handle` came from `OpenProcess` above and is closed once.
    // A failure to close leaves nothing to do.
    _ = unsafe { CloseHandle(handle) };
    read
}

/// The id of the process that made the window, or zero for a handle that
/// names no window.
pub(crate) fn process(hwnd: HWND) -> u32 {
    let mut process = 0_u32;
    // SAFETY: the pointer is to `process`, which the call fills.
    unsafe { GetWindowThreadProcessId(hwnd, Some(&raw mut process)) };
    process
}

/// True when `hwnd` and the foreground window are in the same top-level
/// window. The keyboard is in that window and no other.
pub(crate) fn in_front(hwnd: HWND) -> bool {
    // SAFETY: a handle that names no window makes the call return null.
    let top = |hwnd| unsafe { GetAncestor(hwnd, GA_ROOT) };
    // SAFETY: the call takes no argument.
    let front = top(unsafe { GetForegroundWindow() });
    !front.is_invalid() && front == top(hwnd)
}

/// The top-level window at the screen point (`x`, `y`), or a null handle:
/// the window Windows finds there, which is the one on top that is neither
/// hidden nor disabled, or the one that window is inside. The point is in
/// the pixels this thread's DPI awareness makes Windows use.
pub(crate) fn top_at(x: i32, y: i32) -> HWND {
    // SAFETY: the call takes the point by value, and returns null where
    // no window is.
    let at = unsafe { WindowFromPoint(POINT { x, y }) };
    // SAFETY: a handle that names no window makes the call return null.
    unsafe { GetAncestor(at, GA_ROOT) }
}

/// True when `hwnd` is the top-level window at the screen point (`top_at`).
pub(crate) fn shows_at(hwnd: HWND, x: i32, y: i32) -> bool {
    let top = top_at(x, y);
    !top.is_invalid() && top == hwnd
}

/// The task switcher's rule: a window marked as an app window, or else one
/// that no other window owns and that is neither a tool window nor
/// unable to take the keyboard.
pub(crate) fn in_switcher(style: WINDOW_EX_STYLE, owned: bool) -> bool {
    style.contains(WS_EX_APPWINDOW)
        || !(owned || style.contains(WS_EX_TOOLWINDOW) || style.contains(WS_EX_NOACTIVATE))
}

/// Adds a window to the list that `found` points to.
unsafe extern "system" fn collect(hwnd: HWND, found: LPARAM) -> BOOL {
    // SAFETY: `found` is the pointer the call that lists windows was given,
    // which calls back only on that thread and before it returns, so
    // the vector is alive and nothing else touches it.
    let found = unsafe { &mut *(found.0 as *mut Vec<HWND>) };
    found.push(hwnd);
    true.into()
}

/// The top-level windows on screen of the thread that made `hwnd`. None for
/// a handle that names no window.
pub(crate) fn beside(hwnd: HWND) -> Vec<HWND> {
    let mut found: Vec<HWND> = Vec::new();
    // SAFETY: the call takes the handle by value, and answers 0 for one
    // that names no window.
    let thread = unsafe { GetWindowThreadProcessId(hwnd, None) };
    // 0 would be the calling thread.
    if thread != 0 {
        // SAFETY: `collect` turns the parameter back into the vector it
        // points to, and the vector outlives the call.
        _ = unsafe { EnumThreadWindows(thread, Some(collect), LPARAM(&raw mut found as isize)) };
    }
    found.retain(|at| shown(*at));
    found
}

/// Every top-level window of `desktop`, or with none of the calling
/// thread's desktop. Windows lists another desktop's windows to a process
/// that holds a handle to that desktop, whatever desktop the thread is on.
pub(crate) fn top_level(desktop: Option<HDESK>) -> Result<Vec<HWND>> {
    let mut found: Vec<HWND> = Vec::new();
    let into = LPARAM(&raw mut found as isize);
    // A desktop that has no window yet makes the call fail and sets no
    // error, so the error an earlier call left in this thread would be
    // read as this call's (a refused `open` left "The handle is invalid").
    // SAFETY: the call takes a value and changes this thread's last error.
    unsafe { SetLastError(ERROR_SUCCESS) };
    let listed = match desktop {
        // SAFETY: as below, and `desktop` is a handle its owner keeps open
        // for as long as it lists.
        Some(desktop) => unsafe { EnumDesktopWindows(Some(desktop), Some(collect), into) },
        // SAFETY: `collect` turns the parameter back into the vector it
        // points to, and the vector outlives the call.
        None => unsafe { EnumWindows(Some(collect), into) },
    };
    match listed {
        Ok(()) => Ok(found),
        // A desktop that has no window yet makes the call fail with no
        // error set ("The operation completed successfully"): no windows.
        Err(nothing) if nothing.code().is_ok() && found.is_empty() => Ok(found),
        Err(error) => Err(error),
    }
}

/// True for a window that is on screen: visible, not hidden by the
/// compositor (a suspended app, another virtual desktop), not the desktop.
pub(crate) fn shown(hwnd: HWND) -> bool {
    // SAFETY: a handle that names no window makes the call return false.
    let visible = unsafe { IsWindowVisible(hwnd) }.as_bool();
    // SAFETY: the call takes no argument.
    let desktop = unsafe { GetShellWindow() };
    visible && hwnd != desktop && !cloaked(hwnd)
}

/// True for a window the compositor hides though it counts as visible.
pub(crate) fn cloaked(hwnd: HWND) -> bool {
    let mut cloaked = 0_u32;
    // SAFETY: this attribute is one 32-bit value, and the pointer and size
    // passed are those of `cloaked`.
    let read = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            (&raw mut cloaked).cast(),
            size_of::<u32>() as u32,
        )
    };
    read.is_ok() && cloaked != 0
}

fn extended_style(hwnd: HWND) -> WINDOW_EX_STYLE {
    // SAFETY: a handle that names no window makes the call return zero.
    WINDOW_EX_STYLE(unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) } as u32)
}

fn owned(hwnd: HWND) -> bool {
    // SAFETY: a handle that names no window makes the call fail.
    unsafe { GetWindow(hwnd, GW_OWNER) }.is_ok()
}

/// When the process behind `handle` started, in the 100-nanosecond steps
/// Windows counts time in.
fn started(handle: HANDLE) -> Option<u64> {
    let mut times = [FILETIME::default(); 4];
    let [created, exited, kernel, user] = &mut times;
    // SAFETY: `handle` is open with the right this call needs, and each
    // pointer is to a `FILETIME` of `times`, which the call fills.
    unsafe { GetProcessTimes(handle, created, exited, kernel, user) }.ok()?;
    let [created, ..] = times;
    Some(u64::from(created.dwHighDateTime) << 32 | u64::from(created.dwLowDateTime))
}

/// The full path of the program the process behind `handle` runs, or
/// nothing when Windows will not say which it is.
pub(crate) fn image_path(handle: HANDLE) -> Option<String> {
    let mut path = vec![0_u16; PATH_UNITS];
    let mut length = PATH_UNITS as u32;
    // SAFETY: `handle` is open, and the call writes at most `length` units
    // into `path`, which holds that many.
    let read = unsafe {
        QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(path.as_mut_ptr()),
            &raw mut length,
        )
    };
    read.ok()?;
    Some(String::from_utf16_lossy(&path[..length as usize]))
}

/// The window's whole title, up to `TITLE_UNITS`, so that a part near its
/// end still finds the window.
pub(crate) fn title(hwnd: HWND) -> String {
    use windows::Win32::UI::WindowsAndMessaging::GetWindowTextLengthW;
    // SAFETY: the call takes no pointer; a handle that names no window makes
    // it return 0.
    let length = unsafe { GetWindowTextLengthW(hwnd) };
    // One more for the zero at the end, and some for a title that grows
    // between the two calls or whose length Windows did not say.
    let units = usize::try_from(length).unwrap_or(0).saturating_add(1);
    let mut text = vec![0_u16; units.clamp(512, TITLE_UNITS)];
    // SAFETY: the call writes only inside the slice it is given.
    let length = unsafe { GetWindowTextW(hwnd, &mut text) };
    String::from_utf16_lossy(&text[..usize::try_from(length).unwrap_or(0)])
}

/// The window's rectangle, or an empty one at the origin for a window that
/// closed while it was being listed.
pub(crate) fn bounds(hwnd: HWND) -> Bounds {
    let mut rect = RECT::default();
    // SAFETY: the pointer is to `rect`, which the call fills.
    _ = unsafe { GetWindowRect(hwnd, &raw mut rect) };
    mapping::bounds(rect).unwrap_or(Bounds {
        x: rect.left,
        y: rect.top,
        width: 0,
        height: 0,
    })
}
