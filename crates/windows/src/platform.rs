//! The `Platform` implementation for Windows.

use std::ffi::c_void;
use std::time::Duration;

use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::{
    Answer, ElementAction, ElementHandle, InputEvent, Platform, RawElement, Window, WindowHandle,
};
use windows::Win32::Foundation::{E_ACCESSDENIED, HWND};
use windows::Win32::UI::Accessibility::UIA_E_TIMEOUT;
use windows::core::HRESULT;

use crate::com::ComApartment;
use crate::tree::TreeReader;
use crate::window_list;

/// Windows, read and acted on through UI Automation. It belongs to the
/// thread that made it.
///
/// An element handle is a number from a counter that only grows, so no two
/// elements ever share one. `reader` keeps the live element behind every
/// handle of each window's latest snapshot, which is what `act` acts on
/// and `element` reads. The counter starts at 1: the element `focused`
/// returns carries the handle 0, which names no element kept.
pub struct WindowsPlatform {
    reader: TreeReader,
    next_handle: u64,
    timeout: Duration,
    // Last, because fields drop in this order and COM must outlive `reader`.
    _apartment: ComApartment,
}

impl WindowsPlatform {
    /// `timeout` is the longest one request to an app may take, so a hung
    /// app fails a snapshot, a read or an action instead of hanging it. A
    /// snapshot makes a few requests, and more when a window hosts other
    /// processes; an action makes two, and a scroll one more for each step
    /// after the first; a read of one element makes two; a read of the
    /// focused element makes one for it and one for each element above it,
    /// then two when it is inside the window asked about.
    ///
    /// It also makes the process per-monitor DPI aware (version 2) when
    /// nothing has set an awareness yet, so that window bounds and element
    /// bounds are in the same physical pixels on a scaled display. A
    /// process whose awareness is already set, by its manifest or by an
    /// earlier call, is left as it is, without an error: its window bounds
    /// may then be scaled while element bounds are not. Windows expects the
    /// awareness to be chosen before a process makes its first window, so
    /// make the platform first.
    pub fn new(timeout: Duration) -> Result<Self, Error> {
        crate::dpi::make_aware();
        let start = |error: windows::core::Error| {
            Error::new(
                ErrorCode::Io,
                format!("UI Automation did not start: {}", error.message()),
            )
        };
        let apartment = ComApartment::new().map_err(start)?;
        Ok(Self {
            reader: TreeReader::new(timeout).map_err(start)?,
            next_handle: 1,
            timeout,
            _apartment: apartment,
        })
    }

    fn snapshot_error(&self, window: WindowHandle, error: &windows::core::Error) -> Error {
        if !window_list::exists(hwnd(window)) {
            return no_window(window);
        }
        self.io_error(error, "read the window")
    }

    /// The error for a failed read of one element: it is gone, or its app
    /// did not answer as it should.
    fn read_error(&self, error: &windows::core::Error) -> Error {
        use windows::Win32::UI::Accessibility::UIA_E_ELEMENTNOTAVAILABLE;
        if error.code() == HRESULT(UIA_E_ELEMENTNOTAVAILABLE as i32) {
            return Error::new(ErrorCode::StaleRef, crate::act::GONE);
        }
        self.io_error(error, "read the element")
    }

    /// The `io` error for a failed request to a window's app. `could_not`
    /// finishes the sentence "UI Automation could not".
    fn io_error(&self, error: &windows::core::Error, could_not: &str) -> Error {
        let message = if error.code() == HRESULT(UIA_E_TIMEOUT as i32) {
            format!(
                "the window's app did not answer within {} ms; it may be busy or hung",
                self.timeout.as_millis()
            )
        } else if error.code() == E_ACCESSDENIED {
            "Windows denied access to the window; if its app runs as administrator, \
             run offhand as administrator too"
                .to_owned()
        } else {
            format!("UI Automation could not {could_not}: {}", error.message())
        };
        Error::new(ErrorCode::Io, message)
    }
}

fn hwnd(window: WindowHandle) -> HWND {
    HWND(window.0 as usize as *mut c_void)
}

fn no_window(window: WindowHandle) -> Error {
    Error::new(
        ErrorCode::StaleRef,
        format!("no window has the handle {}", window.0),
    )
}

/// Refuses a window of offhand, this process or another (`window_list::ours`).
/// The only one offhand makes is the question to the person at the
/// machine, and a caller that could read it or act on it could answer it.
fn not_ours(window: HWND) -> Result<(), Error> {
    if window_list::ours(window) {
        return Err(Error::new(
            ErrorCode::Refused,
            "the window is offhand's own, and offhand neither reads its own windows nor acts \
             on them",
        ));
    }
    Ok(())
}

/// The error for a handle that no window's latest snapshot gave out.
fn unknown(element: ElementHandle) -> Error {
    Error::new(
        ErrorCode::StaleRef,
        format!(
            "no element has the handle {}; take a new snapshot of its window",
            element.0
        ),
    )
}

fn not_built() -> Error {
    Error::new(
        ErrorCode::Unsupported,
        "this is not built yet on Windows; so far offhand can list the windows, read \
         one and act on its elements through accessibility",
    )
}

impl Platform for WindowsPlatform {
    fn windows(&mut self) -> Result<Vec<Window>, Error> {
        window_list::list().map_err(|error| {
            Error::new(
                ErrorCode::Io,
                format!(
                    "Windows could not list the open windows: {}",
                    error.message()
                ),
            )
        })
    }

    fn snapshot(&mut self, window: WindowHandle) -> Result<RawElement, Error> {
        not_ours(hwnd(window))?;
        self.reader
            .read(hwnd(window), &mut self.next_handle)
            .map_err(|error| self.snapshot_error(window, &error))
    }

    fn focused(&mut self, window: WindowHandle) -> Result<Option<RawElement>, Error> {
        if !window_list::exists(hwnd(window)) {
            return Err(no_window(window));
        }
        not_ours(hwnd(window))?;
        let focused = self.reader.focused(hwnd(window));
        focused.map_err(|error| self.read_error(&error))
    }

    fn element(&mut self, element: ElementHandle) -> Result<RawElement, Error> {
        let Some((window, _)) = self.reader.live(element) else {
            return Err(unknown(element));
        };
        // No snapshot is taken of offhand's own windows, so no handle names
        // an element of one; this holds even if that ever changes.
        not_ours(window)?;
        let read = self
            .reader
            .element(element)
            .ok_or_else(|| unknown(element))?;
        read.map_err(|error| self.read_error(&error))
    }

    fn act(&mut self, element: ElementHandle, action: &ElementAction) -> Result<(), Error> {
        let Some((window, live)) = self.reader.live(element) else {
            return Err(unknown(element));
        };
        not_ours(window)?;
        let setting_off = self.reader.auto_set_focus_off();
        self.reader
            .refresh(live)
            .map_err(crate::act::Failed::from)
            .and_then(|fresh| crate::act::perform(&fresh, window, action, setting_off))
            .map_err(|failed| match failed {
                crate::act::Failed::Element(code, why) => Error::new(code, why),
                crate::act::Failed::Os(error) => self.io_error(&error, "act on the element"),
            })
    }

    fn input(&mut self, _event: &InputEvent) -> Result<(), Error> {
        Err(not_built())
    }

    fn confirm(&mut self, question: &str, wait: Duration) -> Result<Answer, Error> {
        crate::dialog::ask(question, wait)
    }
}
