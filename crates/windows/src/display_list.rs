//! The displays of the desktop, numbered as `capture` numbers them, with
//! what Windows says of each. Nothing here changes a display setting.

use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::Bounds;
use offhand_core::platform::Display;
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONULL, MONITORINFO, MonitorFromRect,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::{MONITORINFOF_PRIMARY, USER_DEFAULT_SCREEN_DPI};

use crate::{capture, mapping};

/// Every display, in the order of its number: the rectangles and their
/// order are the ones `capture::display` counts through, so a number here
/// is the number a capture takes.
///
/// The scale is the one set for each display only while this process is
/// per-monitor DPI aware, which `WindowsPlatform::new` makes it. A process
/// that chose another awareness before gets what Windows tells such a
/// process: one scale for every display, or 100.
pub(crate) fn list() -> Result<Vec<Display>, Error> {
    numbered(capture::displays()?, facts)
}

/// The displays with the rectangles `found`, which are in no order, each
/// with its number and with what `facts` says of it: whether it is the
/// primary one, and its dots to the inch.
pub(crate) fn numbered(
    found: Vec<Bounds>,
    facts: impl Fn(Bounds) -> Option<(bool, u32)>,
) -> Result<Vec<Display>, Error> {
    let placed = (1..).zip(capture::in_order(found));
    placed
        .map(|(number, bounds)| {
            let (primary, dpi) = facts(bounds).ok_or_else(|| {
                Error::new(
                    ErrorCode::Io,
                    format!(
                        "Windows did not say what display {number} is; the displays may have \
                         changed while they were listed, so list them again"
                    ),
                )
            })?;
            Ok(Display {
                number,
                bounds,
                scale_percent: percent(dpi),
                primary,
            })
        })
        .collect()
}

/// The scale Windows shows in its display settings, for a display with
/// `dpi` dots to the inch: 96 of them is 100 percent. Windows keeps the
/// dots as a whole number, so the percent is rounded to the nearest one.
pub(crate) const fn percent(dpi: u32) -> u32 {
    let unit = USER_DEFAULT_SCREEN_DPI;
    (dpi.saturating_mul(100).saturating_add(unit / 2)) / unit
}

/// Whether the display that covers exactly `bounds` is the primary one, and
/// its dots to the inch. None when no display covers exactly that
/// rectangle any more, or Windows will not answer for it.
fn facts(bounds: Bounds) -> Option<(bool, u32)> {
    let rect = RECT {
        left: bounds.x,
        top: bounds.y,
        right: bounds.x.checked_add_unsigned(bounds.width)?,
        bottom: bounds.y.checked_add_unsigned(bounds.height)?,
    };
    // SAFETY: the pointer is to `rect`, which the call only reads. A
    // rectangle on no display makes it return null.
    let monitor = unsafe { MonitorFromRect(&raw const rect, MONITOR_DEFAULTTONULL) };
    if monitor.is_invalid() {
        return None;
    }
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..MONITORINFO::default()
    };
    // SAFETY: the pointer is to `info`, whose first field holds its size,
    // which tells the call how much it may fill. A handle that names no
    // display makes it return false.
    let answered = unsafe { GetMonitorInfoW(monitor, &raw mut info) };
    // The display with the most of the rectangle on it is the one that
    // was listed only when it covers the same rectangle.
    if !answered.as_bool() || mapping::bounds(info.rcMonitor) != Some(bounds) {
        return None;
    }
    let (mut across, mut down) = (0_u32, 0_u32);
    // SAFETY: both pointers are to numbers the call fills. A handle that
    // names no display makes it fail.
    let asked =
        unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &raw mut across, &raw mut down) };
    asked.ok()?;
    // Windows gives the same number across and down.
    Some((info.dwFlags & MONITORINFOF_PRIMARY != 0, across))
}
