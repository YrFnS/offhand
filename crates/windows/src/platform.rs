//! The `Platform` implementation for Windows.

use std::ffi::c_void;
use std::time::Duration;

use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::{
    ElementAction, ElementHandle, InputEvent, Platform, RawElement, Window, WindowHandle,
};
use windows::Win32::Foundation::{E_ACCESSDENIED, HWND};
use windows::Win32::UI::Accessibility::UIA_E_TIMEOUT;
use windows::core::HRESULT;

use crate::com::ComApartment;
use crate::tree::TreeReader;
use crate::window_list;

/// Windows, read through UI Automation. It belongs to the thread that made
/// it.
///
/// An element handle is a number from a counter that only grows, so no two
/// elements ever share one. Nothing resolves a handle yet: `act` is not
/// built.
pub struct WindowsPlatform {
    reader: TreeReader,
    next_handle: u64,
    timeout: Duration,
    // Last, because fields drop in this order and COM must outlive `reader`.
    _apartment: ComApartment,
}

impl WindowsPlatform {
    /// `timeout` is the longest one request to an app may take, so a hung
    /// app fails a snapshot instead of hanging it. A snapshot makes a few
    /// requests, and more when a window hosts other processes.
    pub fn new(timeout: Duration) -> Result<Self, Error> {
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
            return Error::new(
                ErrorCode::StaleRef,
                format!("no window has the handle {}", window.0),
            );
        }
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
            format!(
                "UI Automation could not read the window: {}",
                error.message()
            )
        };
        Error::new(ErrorCode::Io, message)
    }
}

fn hwnd(window: WindowHandle) -> HWND {
    HWND(window.0 as usize as *mut c_void)
}

fn not_built() -> Error {
    Error::new(
        ErrorCode::Unsupported,
        "acting is not built yet on Windows; offhand can only read the screen",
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
        self.reader
            .read(hwnd(window), &mut self.next_handle)
            .map_err(|error| self.snapshot_error(window, &error))
    }

    fn focused(&mut self, _window: WindowHandle) -> Result<Option<RawElement>, Error> {
        Err(not_built())
    }

    fn element(&mut self, _element: ElementHandle) -> Result<RawElement, Error> {
        Err(not_built())
    }

    fn act(&mut self, _element: ElementHandle, _action: &ElementAction) -> Result<(), Error> {
        Err(not_built())
    }

    fn input(&mut self, _event: &InputEvent) -> Result<(), Error> {
        Err(not_built())
    }
}
