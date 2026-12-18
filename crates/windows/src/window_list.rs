//! The top-level windows a person could switch to.

use std::sync::OnceLock;

use offhand_core::perception::Bounds;
use offhand_core::platform::{Window, WindowHandle};
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, RECT};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GA_ROOT, GA_ROOTOWNER, GW_OWNER, GWL_EXSTYLE, GetAncestor, GetForegroundWindow,
    GetShellWindow, GetWindow, GetWindowLongW, GetWindowRect, GetWindowTextW,
    GetWindowThreadProcessId, IsWindow, IsWindowVisible, WINDOW_EX_STYLE, WS_EX_APPWINDOW,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
};
use windows::core::{BOOL, PWSTR, Result};

use crate::mapping;

/// The longest path Windows allows, in UTF-16 units.
const PATH_UNITS: usize = 32_768;

/// The windows the task switcher would offer, front to back, without
/// offhand's own. None of these calls waits on the app that owns a window,
/// so a hung app cannot stall it.
pub(crate) fn list() -> Result<Vec<Window>> {
    let mut handles = top_level()?;
    // `ours` asks Windows which program owns the window, so it comes last.
    handles.retain(|&hwnd| {
        shown(hwnd) && in_switcher(extended_style(hwnd), owned(hwnd)) && !ours(hwnd)
    });

    // SAFETY: the call takes no argument.
    let foreground = unsafe { GetForegroundWindow() };
    // A dialog is not listed; while it has the keyboard, its owner counts.
    let focused = if handles.contains(&foreground) {
        foreground
    } else {
        // SAFETY: a handle that names no window makes the call return null.
        unsafe { GetAncestor(foreground, GA_ROOTOWNER) }
    };

    Ok(handles
        .into_iter()
        .map(|hwnd| Window {
            handle: WindowHandle(hwnd.0 as usize as u64),
            app: app(hwnd),
            title: title(hwnd),
            bounds: bounds(hwnd),
            focused: hwnd == focused,
        })
        .collect())
}

/// True while `hwnd` names a window.
pub(crate) fn exists(hwnd: HWND) -> bool {
    // SAFETY: the call accepts any value and only answers whether it is a window.
    unsafe { IsWindow(Some(hwnd)) }.as_bool()
}

/// True for a window of offhand: one of this process, such as the question
/// `dialog` shows, or of any process that runs a program with the file
/// name of this one, wherever on disk, because one caller may run several
/// offhands. offhand lists, reads and acts on none of them, so that only
/// the person at the machine can answer a question. A process whose
/// program Windows will not name is not offhand's.
pub(crate) fn ours(hwnd: HWND) -> bool {
    static OWN: OnceLock<Option<String>> = OnceLock::new();
    let process = process(hwnd);
    if process == std::process::id() {
        return true;
    }
    let own = OWN.get_or_init(|| {
        let path = std::env::current_exe().ok()?;
        Some(path.to_string_lossy().into_owned())
    });
    let both = own.as_deref().zip(image_path(process));
    both.is_some_and(|(own, theirs)| mapping::same_program(own, &theirs))
}

/// The id of the process that made the window, or zero for a handle that
/// names no window.
fn process(hwnd: HWND) -> u32 {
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

/// The task switcher's rule: a window marked as an app window, or else one
/// that no other window owns and that is neither a tool window nor
/// unable to take the keyboard.
pub(crate) fn in_switcher(style: WINDOW_EX_STYLE, owned: bool) -> bool {
    style.contains(WS_EX_APPWINDOW)
        || !(owned || style.contains(WS_EX_TOOLWINDOW) || style.contains(WS_EX_NOACTIVATE))
}

fn top_level() -> Result<Vec<HWND>> {
    unsafe extern "system" fn collect(hwnd: HWND, found: LPARAM) -> BOOL {
        // SAFETY: `found` is the pointer `top_level` gave `EnumWindows`,
        // which calls back only on that thread and before it returns, so
        // the vector is alive and nothing else touches it.
        let found = unsafe { &mut *(found.0 as *mut Vec<HWND>) };
        found.push(hwnd);
        true.into()
    }

    let mut found: Vec<HWND> = Vec::new();
    // SAFETY: `collect` turns the parameter back into the vector it points
    // to, and the vector outlives the call.
    unsafe { EnumWindows(Some(collect), LPARAM(&raw mut found as isize)) }?;
    Ok(found)
}

/// True for a window that is on screen: visible, not hidden by the
/// compositor (a suspended app, another virtual desktop), not the desktop.
fn shown(hwnd: HWND) -> bool {
    // SAFETY: a handle that names no window makes the call return false.
    let visible = unsafe { IsWindowVisible(hwnd) }.as_bool();
    // SAFETY: the call takes no argument.
    let desktop = unsafe { GetShellWindow() };
    visible && hwnd != desktop && !cloaked(hwnd)
}

fn cloaked(hwnd: HWND) -> bool {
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

/// The owning program's file name without its extension, or nothing when
/// Windows will not say which program it is.
fn app(hwnd: HWND) -> String {
    image_path(process(hwnd)).map_or_else(String::new, |path| mapping::app_name(&path))
}

/// The full path of the program a process runs, or nothing when Windows
/// will not say which it is.
fn image_path(process: u32) -> Option<String> {
    // SAFETY: the call takes no pointer; an id that names no process fails.
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process) }.ok()?;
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
    // SAFETY: `handle` came from `OpenProcess` above and is closed once.
    // A failure to close leaves nothing to do.
    _ = unsafe { CloseHandle(handle) };
    read.ok()?;
    Some(String::from_utf16_lossy(&path[..length as usize]))
}

fn title(hwnd: HWND) -> String {
    // shortcut: a title longer than 511 UTF-16 units is cut; read the length
    // first if a real title ever is.
    let mut text = [0_u16; 512];
    // SAFETY: the call writes only inside the slice it is given.
    let length = unsafe { GetWindowTextW(hwnd, &mut text) };
    String::from_utf16_lossy(&text[..usize::try_from(length).unwrap_or(0)])
}

/// The window's rectangle, or an empty one at the origin for a window that
/// closed while it was being listed.
fn bounds(hwnd: HWND) -> Bounds {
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
