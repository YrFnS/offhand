//! One look at the agent's own desktop, from the thread of the watch
//! window on the person's: which windows it has and where, and with that
//! where the watch window sits and what it draws where.
//!
//! The drawing is the compositor's. Each window shown is a thumbnail the
//! Desktop Window Manager draws into the watch window from the picture it
//! already keeps of that window, at the display's own rate. offhand copies
//! no pixel and asks the window's app for nothing, so no look and no frame
//! waits on an app or makes one wait: an app that hangs hangs nothing here,
//! and a line that acts there is never held up by the watch window.
//!
//! Measured on Windows 11 Pro (10.0.26300), with Character Map on the
//! agent's own desktop: a thumbnail of a window on another desktop draws,
//! and follows the window with no call from offhand; listing that desktop
//! took 0.5 ms and laying out three to five thumbnails 0.9 to 1.7 ms.

use std::ffi::c_void;

use offhand_core::config::{Watch, WatchNow};
use offhand_core::perception::Bounds;
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, POINT, RECT};
use windows::Win32::Graphics::Dwm::{
    DWM_THUMBNAIL_PROPERTIES, DWM_TNP_OPACITY, DWM_TNP_RECTDESTINATION, DWM_TNP_RECTSOURCE,
    DWM_TNP_SOURCECLIENTAREAONLY, DWM_TNP_VISIBLE, DwmQueryThumbnailSourceSize,
    DwmRegisterThumbnail, DwmUnregisterThumbnail, DwmUpdateThumbnailProperties,
};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, InvalidateRect, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromPoint,
};
use windows::Win32::System::JobObjects::{
    IsProcessInJob, JOBOBJECT_BASIC_ACCOUNTING_INFORMATION, JobObjectBasicAccountingInformation,
    QueryInformationJobObject,
};
use windows::Win32::System::StationsAndDesktops::HDESK;
use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetWindowLongW, GetWindowRect, GetWindowThreadProcessId, HWND_TOP, HWND_TOPMOST,
    IsIconic, IsWindowVisible, SET_WINDOW_POS_FLAGS, SW_SHOWNOACTIVATE, SWP_NOACTIVATE,
    SWP_NOZORDER, SWP_SHOWWINDOW, SetWindowPos, ShowWindow, WS_EX_NOACTIVATE,
};
use windows::core::BOOL;

use super::place::{Found, Layout, Lines, Scene, counted, frame, layout, lines, scene};
use super::spot::{Places, Spot};
use crate::{capture, mapping, window_list};

/// The looks of one watch window, and the thumbnails it draws.
pub(super) struct Look {
    /// The watch window, which the thread that looks made.
    window: HWND,
    /// The agent's own desktop and the job of its apps. Both are the
    /// platform's, which ends this thread before it closes them.
    desktop: HDESK,
    job: HANDLE,
    watch: WatchNow,
    /// One for each window drawn, in the order they are drawn in.
    thumbnails: Vec<isize>,
    /// What the last look found and laid out, once one has.
    last: Option<(Scene, Layout)>,
}

impl Look {
    pub(super) const fn new(window: HWND, (desktop, job): (usize, usize), watch: Watch) -> Self {
        Self {
            window,
            desktop: HDESK(desktop as *mut c_void),
            job: HANDLE(job as *mut c_void),
            watch: WatchNow::new(watch),
            thumbnails: Vec::new(),
            last: None,
        }
    }

    /// Looks, and when anything is other than at the last look, moves the
    /// watch window to where it now belongs, without activating it, and
    /// draws in it what is there now. The first look shows it. A watch
    /// window that something hid, minimised or moved since is other than
    /// it was, and is put right the same way. It gives the caption to draw
    /// when that look changed anything, and why the person is not shown
    /// the desktop when it could not put the window where it belongs.
    /// `spot` is the place it has among the watch windows of other servers.
    pub(super) fn again(&mut self, spot: &mut Spot) -> Result<Option<(Lines, u32)>, String> {
        if self.watch.look() {
            // Its places are others in another corner and at another size.
            *spot = Spot::default();
        }
        // The displays are the same on every desktop of the session.
        let screen = capture::displays().ok().as_deref().and_then(frame);
        let screen = screen.ok_or("Windows did not say where the displays are")?;
        let mut seen = scene(found(self.desktop, self.job), running(self.job), screen);
        let (work, dpi) = main_display().ok_or("Windows did not say where the main display is")?;
        let places = Places::new(work, dpi, self.watch.now());
        seen.place = spot.settle(&places);
        let parts: Vec<(usize, Bounds)> = seen
            .windows
            .iter()
            .map(|drawn| (drawn.window, drawn.part))
            .collect();
        let mut laid = layout(&parts, work, dpi, self.watch.now());
        laid.window = places.moved(laid.window, seen.place);
        let first = self.last.is_none();
        // SAFETY: each call takes the handle by value and only looks.
        let (hidden, minimised) = unsafe {
            let hidden = !IsWindowVisible(self.window).as_bool();
            (hidden, IsIconic(self.window).as_bool())
        };
        let as_it_was = self.last.as_ref() == Some(&(seen.clone(), laid.clone()));
        if as_it_was && !hidden && !minimised && self.at() == Some(laid.window) {
            return Ok(None);
        }
        if minimised {
            // SAFETY: the window is this thread's own. This way of showing
            // one brings it back from minimised and does not activate it.
            _ = unsafe { ShowWindow(self.window, SW_SHOWNOACTIVATE) };
        }
        self.clear();
        let place = laid.window;
        let (above, flags) = placing(first, self.watch.now().on_top);
        let (width, height) = (place.width as i32, place.height as i32);
        // SAFETY: the window is this thread's own and alive. The call
        // moves and shows it and, by its flag, does not activate it.
        unsafe { SetWindowPos(self.window, above, place.x, place.y, width, height, flags) }
            .map_err(|error| error.message())?;
        for (drawn, &(source, [left, top, right, bottom])) in seen.windows.iter().zip(&laid.parts) {
            let source = HWND(source as *mut c_void);
            // SAFETY: the destination is this thread's own window; a
            // source that names no window any more makes the call fail.
            let Ok(thumbnail) = (unsafe { DwmRegisterThumbnail(self.window, source) }) else {
                // Gone since it was listed: the next look draws without it.
                continue;
            };
            self.thumbnails.push(thumbnail);
            // Of a window partly off the screen, only the part on it.
            let cut = drawn.cut.map(|cut| from_source(cut, source, thumbnail));
            let [from_left, from_top, to_right, to_bottom] = cut.unwrap_or_default();
            let properties = DWM_THUMBNAIL_PROPERTIES {
                dwFlags: DWM_TNP_RECTDESTINATION
                    | DWM_TNP_VISIBLE
                    | DWM_TNP_OPACITY
                    | DWM_TNP_SOURCECLIENTAREAONLY
                    | cut.map_or(0, |_| DWM_TNP_RECTSOURCE),
                rcDestination: RECT {
                    left,
                    top,
                    right,
                    bottom,
                },
                rcSource: RECT {
                    left: from_left,
                    top: from_top,
                    right: to_right,
                    bottom: to_bottom,
                },
                opacity: u8::MAX,
                fVisible: true.into(),
                fSourceClientAreaOnly: false.into(),
            };
            // SAFETY: the thumbnail was registered just above, and the
            // pointer is to `properties`, which the call only reads.
            _ = unsafe { DwmUpdateThumbnailProperties(thumbnail, &raw const properties) };
        }
        // SAFETY: the window is this thread's own; no rectangle asks for
        // the whole of it to be painted again, caption and background.
        _ = unsafe { InvalidateRect(Some(self.window), None, true) };
        let said = lines(&seen);
        self.last = Some((seen, laid.clone()));
        Ok(Some((said, laid.caption)))
    }

    /// Where the watch window is now, which another program can change.
    fn at(&self) -> Option<Bounds> {
        let mut rect = RECT::default();
        // SAFETY: the pointer is to `rect`, which the call fills.
        unsafe { GetWindowRect(self.window, &raw mut rect) }.ok()?;
        mapping::bounds(rect)
    }

    /// Takes every thumbnail out of the watch window.
    fn clear(&mut self) {
        for thumbnail in self.thumbnails.drain(..) {
            // SAFETY: each was registered by `again` and goes once, here.
            _ = unsafe { DwmUnregisterThumbnail(thumbnail) };
        }
    }
}

impl Drop for Look {
    fn drop(&mut self) {
        self.clear();
    }
}

/// `cut`, the part to draw of the window `source`, as its `thumbnail` counts
/// it. A thumbnail that does not say how large the window is to it is taken
/// to count from the window's own corner.
fn from_source(cut: [i32; 4], source: HWND, thumbnail: isize) -> [i32; 4] {
    // SAFETY: the thumbnail was registered just before and is alive.
    let size = unsafe { DwmQueryThumbnailSourceSize(thumbnail) };
    match (size, bounds(source)) {
        (Ok(size), Some((frame, inset))) => counted(cut, (frame, inset), (size.cx, size.cy)),
        (Err(_), _) | (_, None) => cut,
    }
}

/// How the watch window is put in its place: what it goes above, and the
/// flags of the call. Every look shows it without activating it. Only the
/// `first` one says where it stands among the person's windows, above them
/// all when `on_top`; a later one leaves that as it is.
pub(super) fn placing(first: bool, on_top: bool) -> (Option<HWND>, SET_WINDOW_POS_FLAGS) {
    let shown = SWP_NOACTIVATE | SWP_SHOWWINDOW;
    match (first, on_top) {
        (true, true) => (Some(HWND_TOPMOST), shown),
        (true, false) => (Some(HWND_TOP), shown),
        (false, true | false) => (None, shown | SWP_NOZORDER),
    }
}

/// How many processes `job` holds now: the programs offhand started on the
/// desktop and those they started, with a window or without. A job that
/// will not say holds none.
fn running(job: HANDLE) -> usize {
    let mut counted = JOBOBJECT_BASIC_ACCOUNTING_INFORMATION::default();
    // SAFETY: this class of information is one structure of that type, and
    // the pointer and size passed are those of `counted`.
    let asked = unsafe {
        QueryInformationJobObject(
            Some(job),
            JobObjectBasicAccountingInformation,
            (&raw mut counted).cast(),
            size_of::<JOBOBJECT_BASIC_ACCOUNTING_INFORMATION>() as u32,
            None,
        )
    };
    asked.map_or(0, |()| counted.ActiveProcesses as usize)
}

/// Every window of `desktop` that is not hidden, from the front to the
/// back, with whether `job` holds its process: of any program but offhand
/// itself, whose windows are shown to nobody. None of these calls waits on
/// the app that owns a window. A desktop that cannot be listed has none.
fn found(desktop: HDESK, job: HANDLE) -> Vec<Found> {
    let listed = window_list::top_level(Some(desktop)).unwrap_or_default();
    let shown = listed.into_iter().filter(|&hwnd| window_list::shown(hwnd));
    let made = shown.map(|hwnd| {
        let mut process = 0_u32;
        // SAFETY: the pointer is to `process`, which the call fills.
        unsafe { GetWindowThreadProcessId(hwnd, Some(&raw mut process)) };
        (hwnd, process)
    });
    made.filter(|&(_, process)| process != std::process::id())
        .map(|(hwnd, process)| {
            let (held, app) = maker(process, job);
            // SAFETY: a handle that names no window makes the call return 0.
            let style = unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) } as u32;
            let placed = bounds(hwnd);
            Found {
                window: hwnd.0 as usize,
                process,
                held,
                active: style & WS_EX_NOACTIVATE.0 == 0,
                // SAFETY: a handle that names no window makes the call
                // return false.
                minimised: unsafe { IsIconic(hwnd) }.as_bool(),
                bounds: placed.map(|(bounds, _)| bounds),
                inset: placed.map_or((0, 0), |(_, inset)| inset),
                app,
            }
        })
        .collect()
}

/// Whether `job` holds `process`, which made a window, and the name of its
/// program. A process Windows will not open is held by no job of offhand's.
fn maker(process: u32, job: HANDLE) -> (bool, String) {
    // SAFETY: the call takes no pointer; an id that names no process fails.
    let opened = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process) };
    let Ok(handle) = opened else {
        return (false, String::new());
    };
    let mut held = BOOL::default();
    // SAFETY: both handles are open, and the pointer is to `held`.
    let asked = unsafe { IsProcessInJob(handle, Some(job), &raw mut held) };
    let path = window_list::image_path(handle);
    // SAFETY: `handle` came from `OpenProcess` above and is closed once.
    _ = unsafe { CloseHandle(handle) };
    let app = path.as_deref().map(mapping::app_name).unwrap_or_default();
    (asked.is_ok() && held.as_bool(), app)
}

/// The rectangle the compositor draws `hwnd` in: the window's own without
/// the unseen border Windows puts around one that can be resized, which is
/// also what a thumbnail of it shows. With it, how far inside the window's
/// own rectangle it starts, to the right and down. None for a window that
/// covers no pixel.
fn bounds(hwnd: HWND) -> Option<(Bounds, (i32, i32))> {
    let mut own = RECT::default();
    // SAFETY: the pointer is to `own`, which the call fills.
    unsafe { GetWindowRect(hwnd, &raw mut own) }.ok()?;
    let drawn = crate::frame::drawn(hwnd).unwrap_or(own);
    Some((
        mapping::bounds(drawn)?,
        (drawn.left - own.left, drawn.top - own.top),
    ))
}

/// The part of the person's main display that no taskbar covers, and the
/// display's dots to the inch.
fn main_display() -> Option<(Bounds, u32)> {
    // SAFETY: the call takes a point by value; the main display is the
    // one that holds the point 0,0, and the flag names it for any other.
    let monitor = unsafe { MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY) };
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..MONITORINFO::default()
    };
    // SAFETY: the pointer is to `info`, whose first field holds its size.
    if !unsafe { GetMonitorInfoW(monitor, &raw mut info) }.as_bool() {
        return None;
    }
    let (mut across, mut down) = (0_u32, 0_u32);
    // SAFETY: both pointers are to numbers the call fills.
    unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &raw mut across, &raw mut down) }.ok()?;
    Some((mapping::bounds(info.rcWork)?, across))
}
