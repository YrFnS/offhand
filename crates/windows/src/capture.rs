//! The pixels of one window or one display, through GDI. Nothing here posts
//! input, moves a window or brings one to the front.

use std::ffi::c_void;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::Bounds;
use offhand_core::platform::{Aside, Captured, Missed};
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CAPTUREBLT, CreateCompatibleDC, CreateDCW,
    CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, EnumDisplayMonitors, GdiFlush,
    HBITMAP, HDC, HGDIOBJ, HMONITOR, SRCCOPY, SelectObject,
};
use windows::Win32::Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow};
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowDisplayAffinity, GetWindowRect, IsIconic, PW_RENDERFULLCONTENT,
};
use windows::core::{BOOL, PCWSTR, w};

use crate::{frame, mapping};

/// Where windows are drawn. A hung app may never end the drawing, and its
/// thread is then left behind with the picture it was drawn into.
static DRAWING: Aside = Aside::new();

/// The window `hwnd` as itself, whatever covers it on screen: Windows draws
/// the window into a picture in memory. The picture is the part of the
/// window that shows (see `frame`), in the pixels of the screen, so a pixel
/// of it is a screen point of the window. The rest of the window's rectangle
/// is drawn too and comes out as junk, so it is cut off.
///
/// A minimised window, and one whose app keeps its content out of
/// captures, is `unsupported`. The app that owns the window takes part in
/// the drawing, so it runs on a thread of its own and is given `timeout`:
/// a hung app fails the capture with `io` instead of hanging it. The window
/// is then not drawn again until that drawing has ended, so a hung window
/// has one thread at most, and while too many windows have one, no window is
/// drawn (see `Aside`).
pub(crate) fn window(hwnd: HWND, timeout: Duration) -> Result<Captured, Error> {
    // SAFETY: a handle that names no window makes the call return false.
    if unsafe { IsIconic(hwnd) }.as_bool() {
        return Err(Error::new(
            ErrorCode::Unsupported,
            "the window is minimised, so it shows no picture; restore it first",
        ));
    }
    let mut affinity = 0_u32;
    // SAFETY: the pointer is to `affinity`, which the call fills.
    let asked = unsafe { GetWindowDisplayAffinity(hwnd, &raw mut affinity) };
    // Windows does not answer for every window; one it does not answer for
    // is captured, and comes out black if it is protected after all.
    if asked.is_ok() && affinity != 0 {
        return Err(Error::new(
            ErrorCode::Unsupported,
            "the window's app keeps its content out of screenshots",
        ));
    }
    let mut rect = RECT::default();
    // SAFETY: the pointer is to `rect`, which the call fills.
    unsafe { GetWindowRect(hwnd, &raw mut rect) }.map_err(|error| failed(&error))?;
    let bounds = mapping::bounds(rect)
        .ok_or_else(|| Error::new(ErrorCode::Io, "the window covers no pixel of the screen"))?;

    let shows = frame::visible(hwnd, bounds);

    // A window handle is a number that any thread may use.
    let number = hwnd.0 as usize;
    let turn = Turn::of(number).ok_or_else(still_drawn)?;
    let drawn = DRAWING.run(timeout, move || {
        let _turn = turn;
        drawn(HWND(number as *mut c_void), bounds, shows)
    });
    drawn.unwrap_or_else(|missed| Err(not_drawn(missed, timeout)))
}

/// The windows that are being drawn now, by handle.
static DRAWN_NOW: Mutex<Vec<usize>> = Mutex::new(Vec::new());

/// The drawing of one window, from its start to its end, which for a hung app
/// may never come.
pub(crate) struct Turn(usize);

impl Turn {
    /// None while an earlier drawing of `window` has not ended.
    pub(crate) fn of(window: usize) -> Option<Self> {
        let mut drawn_now = DRAWN_NOW.lock().unwrap_or_else(PoisonError::into_inner);
        if drawn_now.contains(&window) {
            return None;
        }
        drawn_now.push(window);
        Some(Self(window))
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        let mut drawn_now = DRAWN_NOW.lock().unwrap_or_else(PoisonError::into_inner);
        drawn_now.retain(|window| *window != self.0);
    }
}

/// The `io` error for a window that an earlier capture still has drawn.
fn still_drawn() -> Error {
    Error::new(
        ErrorCode::Io,
        "the window's app has not finished drawing the window for an earlier picture, so it was \
         not asked again; it may be busy or hung",
    )
}

/// The `io` error for a window whose drawing gave no answer.
pub(crate) fn not_drawn(missed: Missed, timeout: Duration) -> Error {
    let why = match missed {
        Missed::Late => format!(
            "the window's app did not draw the window within {} ms; it may be busy or hung",
            timeout.as_millis()
        ),
        Missed::Panicked => {
            "a fault in offhand ended the drawing of the window; it is no fault of the app"
                .to_owned()
        }
        Missed::Full(left) => format!(
            "{left} windows that offhand asked for a picture before are still not drawn, so it \
             asked for no other; close the app that hangs, or start offhand again"
        ),
    };
    Error::new(ErrorCode::Io, why)
}

/// The window `hwnd`, drawn into a picture the size of `bounds`, its whole
/// rectangle, and cut to the part that `shows`.
fn drawn(hwnd: HWND, bounds: Bounds, shows: Bounds) -> Result<Captured, Error> {
    let canvas = Canvas::new(bounds)?;
    // SAFETY: `canvas.dc` is a device context that lives until `canvas` is
    // dropped, with a bitmap the size of the window selected into it. A
    // handle that names no window makes the call fail.
    let drew = unsafe { PrintWindow(hwnd, canvas.dc, PRINT_WINDOW_FLAGS(PW_RENDERFULLCONTENT)) };
    if !drew.as_bool() {
        return Err(Error::new(
            ErrorCode::Io,
            "Windows could not draw the window into a picture",
        ));
    }
    Ok(canvas.captured(bounds, shows))
}

/// The display with the number `number` as the person sees it, with every
/// window on it and without the mouse pointer. Display 1 is the main one;
/// see `in_order`.
pub(crate) fn display(number: u32) -> Result<Captured, Error> {
    let displays = in_order(displays()?);
    let place = number.checked_sub(1).map(|before| before as usize);
    let Some(bounds) = place.and_then(|place| displays.get(place).copied()) else {
        return Err(Error::new(
            ErrorCode::StaleRef,
            format!(
                "no display has the number {number}; this computer has {}",
                displays.len()
            ),
        ));
    };
    let canvas = Canvas::new(bounds)?;
    // SAFETY: the name is a constant string that ends in a zero, and the
    // other arguments are null, which asks for the whole desktop.
    let screen = unsafe { CreateDCW(w!("DISPLAY"), PCWSTR::null(), PCWSTR::null(), None) };
    if screen.is_invalid() {
        return Err(failed(&windows::core::Error::from_thread()));
    }
    // SAFETY: both device contexts are alive, and the destination holds a
    // bitmap of the size copied. The source is the desktop, whose
    // coordinates are those `bounds` is in.
    let copied = unsafe {
        BitBlt(
            canvas.dc,
            0,
            0,
            canvas.width,
            canvas.height,
            Some(screen),
            bounds.x,
            bounds.y,
            SRCCOPY | CAPTUREBLT,
        )
    };
    // SAFETY: `screen` came from `CreateDCW` above and is deleted once.
    _ = unsafe { DeleteDC(screen) };
    copied.map_err(|error| failed(&error))?;
    Ok(canvas.captured(bounds, bounds))
}

/// The displays in the order their numbers count them: the main display,
/// which is the one that holds the point 0,0, then the others from left to
/// right, and from top to bottom where two start at the same place across.
pub(crate) fn in_order(mut displays: Vec<Bounds>) -> Vec<Bounds> {
    let main = |display: &Bounds| {
        let holds = |start: i32, size: u32| start <= 0 && i64::from(start) + i64::from(size) > 0;
        holds(display.x, display.width) && holds(display.y, display.height)
    };
    displays.sort_by_key(|display| (!main(display), display.x, display.y));
    displays
}

/// The rectangle of every display of the desktop, in the pixels window
/// bounds are in, in no order.
pub(crate) fn displays() -> Result<Vec<Bounds>, Error> {
    unsafe extern "system" fn collect(_: HMONITOR, _: HDC, rect: *mut RECT, found: LPARAM) -> BOOL {
        // SAFETY: `found` is the pointer `displays` gave
        // `EnumDisplayMonitors`, which calls back only on that thread and
        // before it returns, so the vector is alive and nothing else
        // touches it. `rect` points to the display's rectangle for the
        // length of this call.
        let (found, rect) = unsafe { (&mut *(found.0 as *mut Vec<Bounds>), *rect) };
        found.extend(mapping::bounds(rect));
        true.into()
    }

    let mut found: Vec<Bounds> = Vec::new();
    // SAFETY: `collect` turns the parameter back into the vector it points
    // to, and the vector outlives the call.
    let listed =
        unsafe { EnumDisplayMonitors(None, None, Some(collect), LPARAM(&raw mut found as isize)) };
    if listed.as_bool() {
        Ok(found)
    } else {
        Err(Error::new(
            ErrorCode::Io,
            "Windows could not list the displays",
        ))
    }
}

/// A picture in memory that Windows draws into: a device context with a
/// bitmap of its own selected into it, both freed when it is dropped.
struct Canvas {
    dc: HDC,
    bitmap: HBITMAP,
    /// The bitmap the device context came with, put back before it goes.
    before: HGDIOBJ,
    width: i32,
    height: i32,
    /// The bitmap's pixels: four bytes each, row by row from the top.
    pixels: *const u8,
    /// How many bytes `pixels` points to.
    bytes: usize,
}

impl Canvas {
    /// A picture of the size of `bounds`, in pixels.
    fn new(bounds: Bounds) -> Result<Self, Error> {
        let too_large = || Error::new(ErrorCode::Io, "the picture is too large to hold in memory");
        let (Ok(width), Ok(height)) = (i32::try_from(bounds.width), i32::try_from(bounds.height))
        else {
            return Err(too_large());
        };
        let bytes = (bounds.width as usize)
            .checked_mul(bounds.height as usize)
            .and_then(|pixels| pixels.checked_mul(4))
            .ok_or_else(too_large)?;
        let form = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                // A negative height puts the top row first.
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..BITMAPINFOHEADER::default()
            },
            ..BITMAPINFO::default()
        };
        // SAFETY: the call takes no pointer; no device context asks for
        // one that fits the screen.
        let dc = unsafe { CreateCompatibleDC(None) };
        if dc.is_invalid() {
            return Err(failed(&windows::core::Error::from_thread()));
        }
        let mut pixels = std::ptr::null_mut::<c_void>();
        // SAFETY: `form` describes a bitmap with no colour table, so the
        // call reads no further than the structure, and it writes the
        // address of the pixels it allocates to `pixels`.
        let made = unsafe {
            CreateDIBSection(
                Some(dc),
                &raw const form,
                DIB_RGB_COLORS,
                &raw mut pixels,
                None,
                0,
            )
        };
        let bitmap = match made {
            Ok(bitmap) if !pixels.is_null() => bitmap,
            refused => {
                // SAFETY: `dc` came from `CreateCompatibleDC` above and is
                // deleted once; a bitmap made without pixels is too.
                unsafe {
                    if let Ok(bitmap) = refused {
                        _ = DeleteObject(bitmap.into());
                    }
                    _ = DeleteDC(dc);
                }
                return Err(too_large());
            }
        };
        // SAFETY: both handles were made above and are alive.
        let before = unsafe { SelectObject(dc, bitmap.into()) };
        Ok(Self {
            dc,
            bitmap,
            before,
            width,
            height,
            pixels: pixels.cast(),
            bytes,
        })
    }

    /// What was drawn, as a capture of `shows`, a part of `bounds`, the place
    /// it was made for.
    fn captured(&self, bounds: Bounds, shows: Bounds) -> Captured {
        // SAFETY: the call takes no argument. It returns once Windows has
        // finished drawing into the bitmap, which is when its pixels may
        // be read.
        _ = unsafe { GdiFlush() };
        // SAFETY: the bitmap is alive until `self` is dropped, Windows
        // allocated `bytes` bytes for it (32 bits a pixel leaves no gap
        // between rows), and nothing draws into it while this reads.
        let pixels = unsafe { std::slice::from_raw_parts(self.pixels, self.bytes) };
        Captured {
            bounds: shows,
            width: shows.width,
            height: shows.height,
            rgb: part(pixels, bounds, shows),
        }
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        // SAFETY: the handles were made in `new`, are alive, and are freed
        // here once; the bitmap is taken out of the device context first.
        unsafe {
            SelectObject(self.dc, self.before);
            _ = DeleteObject(self.bitmap.into());
            _ = DeleteDC(self.dc);
        }
    }
}

/// The pixels of `shows`, a part of `bounds`, out of `pixels`, which are
/// those of `bounds` as Windows keeps them, as red, green and blue.
pub(crate) fn part(pixels: &[u8], bounds: Bounds, shows: Bounds) -> Vec<u8> {
    let inside = |from: i32, start: i32| from.abs_diff(start) as usize;
    let (left, top) = (inside(shows.x, bounds.x), inside(shows.y, bounds.y));
    let (row, kept) = (bounds.width as usize * 4, shows.width as usize * 4);
    let mut part = Vec::with_capacity(kept / 4 * 3 * shows.height as usize);
    for line in pixels
        .chunks_exact(row)
        .skip(top)
        .take(shows.height as usize)
    {
        part.extend(rgb(&line[left * 4..][..kept]));
    }
    part
}

/// Pixels as Windows keeps them, blue, green, red and a fourth byte, as
/// red, green and blue.
pub(crate) fn rgb(pixels: &[u8]) -> Vec<u8> {
    let mut rgb = Vec::with_capacity(pixels.len() / 4 * 3);
    for [blue, green, red, _] in pixels.as_chunks::<4>().0 {
        rgb.extend([red, green, blue]);
    }
    rgb
}

/// The `io` error for a failed call to Windows.
fn failed(error: &windows::core::Error) -> Error {
    Error::new(
        ErrorCode::Io,
        format!("Windows could not take the picture: {}", error.message()),
    )
}
