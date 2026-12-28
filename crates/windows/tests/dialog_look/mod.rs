//! What the tests of the question read of its window, with calls that only
//! look.

use std::thread::{self, JoinHandle, sleep};
use std::time::Duration;

use offhand_core::error::ErrorCode;
use offhand_core::platform::{Platform, WindowHandle};
use offhand_windows::WindowsPlatform;
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GA_ROOT, GW_CHILD, GW_HWNDNEXT, GWL_EXSTYLE, GWL_STYLE, GetAncestor, GetDlgItem,
    GetForegroundWindow, GetWindow, GetWindowLongW, GetWindowRect, GetWindowTextW,
    GetWindowThreadProcessId, IDCANCEL, IDOK, WINDOW_LONG_PTR_INDEX, WS_EX_TOPMOST,
    WindowFromPoint,
};
use windows::core::w;

use crate::common::wait_for;

/// `SS_NOPREFIX` of winuser.h: a text control that shows `&` as it is. Its
/// binding sits behind a feature this crate does not turn on.
const SS_NOPREFIX: u32 = 0x80;

/// The question's window, while one is on screen: known by its class.
pub fn the_box() -> Option<HWND> {
    // SAFETY: both strings are literals that end in a zero.
    unsafe { FindWindowW(w!("offhand question"), w!("offhand")) }.ok()
}

/// Where a window is on the screen.
pub fn place(window: HWND) -> RECT {
    let mut place = RECT::default();
    // SAFETY: the pointer is to `place`, which the call fills.
    unsafe { GetWindowRect(window, &raw mut place) }.expect("the window has a place");
    place
}

/// The top-level window that shows at a point of the screen.
pub fn shows_at(point: POINT) -> HWND {
    // SAFETY: both calls take a value, and answer null where no window is.
    unsafe { GetAncestor(WindowFromPoint(point), GA_ROOT) }
}

pub fn middle(place: RECT) -> POINT {
    POINT {
        x: (place.left + place.right) / 2,
        y: (place.top + place.bottom) / 2,
    }
}

/// Whether `window` is above the window numbered `other` among the windows
/// of the desktop: `other` is one of those under it.
pub fn above(window: HWND, other: usize) -> bool {
    // SAFETY: a handle that names no window makes the call fail.
    let mut next = unsafe { GetWindow(window, GW_HWNDNEXT) };
    while let Ok(under) = next {
        if under.0 as usize == other {
            return true;
        }
        // SAFETY: as above.
        next = unsafe { GetWindow(under, GW_HWNDNEXT) };
    }
    false
}

pub fn foreground() -> usize {
    // SAFETY: the call takes no argument.
    unsafe { GetForegroundWindow() }.0 as usize
}

pub fn text(window: HWND) -> String {
    let mut text = [0_u16; 1024];
    // SAFETY: the call writes only inside the slice it is given.
    let length = unsafe { GetWindowTextW(window, &mut text) };
    String::from_utf16_lossy(&text[..usize::try_from(length).unwrap_or(0)])
}

pub fn style(window: HWND, which: WINDOW_LONG_PTR_INDEX) -> u32 {
    // SAFETY: a handle that names no window makes the call return zero.
    (unsafe { GetWindowLongW(window, which) }) as u32
}

pub fn children(window: HWND) -> Vec<HWND> {
    let mut found = Vec::new();
    // SAFETY: a handle that names no window makes the call fail.
    let mut next = unsafe { GetWindow(window, GW_CHILD) };
    while let Ok(child) = next {
        found.push(child);
        // SAFETY: as above.
        next = unsafe { GetWindow(child, GW_HWNDNEXT) };
    }
    found
}

/// What a second thread saw of the box while the first waited in `confirm`.
pub struct Seen {
    /// The box is a window of this process.
    pub ours: bool,
    pub listed: bool,
    pub snapshot: Option<ErrorCode>,
    pub focused: Option<ErrorCode>,
    pub in_front: bool,
    pub topmost: bool,
    /// The window in front while the box was up.
    pub front: usize,
    /// The box is above that window, or that window is itself one that
    /// stays above others, or there is none.
    pub above_front: bool,
    /// At its middle the box is what shows.
    pub shows: bool,
    /// What the buttons say, the one that means yes first.
    pub buttons: [String; 2],
    /// A child shows `question` letter for letter, and `&` as it is.
    pub plain: bool,
}

/// Looks at the box that is about to open, through a platform of its own
/// and with calls that only read.
pub fn watch(question: &'static str) -> JoinHandle<Seen> {
    thread::spawn(move || {
        let found = wait_for(the_box).expect("the box opens");
        // A moment for Windows to settle which window is in front.
        sleep(Duration::from_millis(500));
        let platform = WindowsPlatform::new(Duration::from_secs(5));
        let mut platform = platform.expect("UI Automation starts on a desktop");
        let handle = WindowHandle(found.0 as usize as u64);
        let mut process = 0_u32;
        // SAFETY: the pointer is to `process`, which the call fills.
        unsafe { GetWindowThreadProcessId(found, Some(&raw mut process)) };
        let button = |id: i32| {
            // SAFETY: a handle that names no window makes the call fail.
            let button = unsafe { GetDlgItem(Some(found), id) };
            text(button.expect("the box has this button"))
        };
        let shows_it =
            |child: &HWND| text(*child) == question && style(*child, GWL_STYLE) & SS_NOPREFIX != 0;
        let front = foreground();
        let front_stays_above = style(HWND(front as *mut _), GWL_EXSTYLE) & WS_EX_TOPMOST.0 != 0;
        Seen {
            front,
            above_front: front == 0 || front_stays_above || above(found, front),
            shows: shows_at(middle(place(found))) == found,
            ours: process == std::process::id(),
            listed: platform
                .windows()
                .expect("the open windows can be listed")
                .iter()
                .any(|window| window.handle == handle),
            snapshot: platform.snapshot(handle).err().map(|error| error.code),
            focused: platform.focused(handle).err().map(|error| error.code),
            in_front: foreground() == found.0 as usize,
            topmost: style(found, GWL_EXSTYLE) & WS_EX_TOPMOST.0 != 0,
            buttons: [button(IDOK.0), button(IDCANCEL.0)],
            plain: children(found).iter().any(shows_it),
        }
    })
}
