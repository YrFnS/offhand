//! The clipboard while this program has it open.
//!
//! The memory behind a handle on the clipboard belongs to Windows. It is good
//! for as long as the clipboard is open, so it is copied before that ends, and
//! memory that Windows took is not freed here.

use std::time::{Duration, Instant};

use offhand_core::error::{Error, ErrorCode};
use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND};
use windows::Win32::Graphics::Gdi::{
    DeleteEnhMetaFile, GetEnhMetaFileBits, HENHMETAFILE, SetEnhMetaFileBits,
};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, EnumClipboardFormats, GetClipboardData,
    GetClipboardFormatNameW, GetClipboardSequenceNumber, IsClipboardFormatAvailable, OpenClipboard,
    SetClipboardData,
};
use windows::Win32::System::Memory::{
    GMEM_MOVEABLE, GMEM_ZEROINIT, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, HWND_MESSAGE, WINDOW_EX_STYLE, WINDOW_STYLE,
};
use windows::core::w;

use super::forms::{self, Form};

/// The rest between two tries to open it.
const REST: Duration = Duration::from_millis(10);

/// The window that owns what is put there. Windows gives the clipboard to a
/// window, and takes nothing from a program that opened it with none. No
/// screen shows a message-only window.
struct Owner(HWND);

impl Owner {
    fn new() -> windows::core::Result<Self> {
        // SAFETY: the class is one of Windows' own and both names are
        // literals; the window has no menu and no data of ours.
        unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                w!("offhand clipboard"),
                WINDOW_STYLE(0),
                0,
                0,
                0,
                0,
                Some(HWND_MESSAGE),
                None,
                None,
                None,
            )
        }
        .map(Self)
    }
}

impl Drop for Owner {
    fn drop(&mut self) {
        // SAFETY: `new` made the window on this thread, as `Opened` never
        // leaves it.
        _ = unsafe { DestroyWindow(self.0) };
    }
}

/// The open clipboard. Dropping it closes it, then its window goes.
pub(crate) struct Opened {
    _owner: Owner,
}

impl Opened {
    /// Opens it, trying for as long as `within` while another program has it.
    /// One that opened only later is closed again untouched, as nobody may
    /// wait for it any more.
    pub(crate) fn within(within: Duration) -> Result<Self, Error> {
        let until = Instant::now() + within;
        let owner = Owner::new().map_err(|error| failed(&error))?;
        // SAFETY: the window is alive and this thread's.
        while let Err(error) = unsafe { OpenClipboard(Some(owner.0)) } {
            if Instant::now() >= until {
                return Err(busy(&error.to_string()));
            }
            std::thread::sleep(REST);
        }
        let opened = Self { _owner: owner };
        if Instant::now() > until {
            return Err(busy("it was free too late"));
        }
        Ok(opened)
    }

    /// Every format there, in the order its app put them, Windows' own
    /// conversions included.
    pub(super) fn formats(&self) -> Vec<u32> {
        let next = |format: u32| {
            // SAFETY: the clipboard is open, and the call takes a number.
            let next = unsafe { EnumClipboardFormats(format) };
            (next != 0).then_some(next)
        };
        std::iter::successors(next(0), |&format| next(format)).collect()
    }

    /// The bytes of `format`, or None when it is not there or its app does not
    /// give it. `refused` over `most` bytes.
    pub(crate) fn bytes(&self, format: u32, most: usize) -> Result<Option<Vec<u8>>, Error> {
        // SAFETY: the clipboard is open. The handle stays Windows' own and is
        // used only while it is.
        let Ok(handle) = (unsafe { GetClipboardData(format) }) else {
            return Ok(None);
        };
        if format == forms::PICTURE {
            return drawn(HENHMETAFILE(handle.0), most);
        }
        let memory = HGLOBAL(handle.0);
        // SAFETY: a format that is not one of GDI's is global memory, and the
        // call answers 0 for a handle that is none.
        let size = unsafe { GlobalSize(memory) };
        if size > most {
            return Err(too_much());
        }
        if size == 0 {
            return Ok(Some(Vec::new()));
        }
        // SAFETY: as above; null is looked for before it is read.
        let start = unsafe { GlobalLock(memory) }.cast::<u8>();
        if start.is_null() {
            return Ok(None);
        }
        // SAFETY: the memory is `size` bytes long, locked, and nobody writes
        // it while the clipboard is open.
        let bytes = unsafe { std::slice::from_raw_parts(start, size) }.to_vec();
        // SAFETY: locked just above. The call reports the last unlock as an
        // error with the code for none.
        _ = unsafe { GlobalUnlock(memory) };
        Ok(Some(bytes))
    }

    /// Puts `forms` there in place of everything that is. Tries every one,
    /// and answers the first that Windows did not take.
    pub(crate) fn replace(&mut self, forms: &[Form]) -> Result<(), Error> {
        // SAFETY: the clipboard is open, for a window of this thread.
        unsafe { EmptyClipboard() }.map_err(|error| failed(&error))?;
        forms
            .iter()
            .map(|form| self.add(form))
            .fold(Ok(()), Result::and)
    }

    fn add(&mut self, form: &Form) -> Result<(), Error> {
        if form.format == forms::PICTURE {
            // SAFETY: the call reads the slice and makes a picture of its own.
            let picture = unsafe { SetEnhMetaFileBits(&form.bytes) };
            if picture.is_invalid() {
                return Err(failed(&windows::core::Error::from_thread()));
            }
            // SAFETY: the clipboard is open and emptied, so it is this
            // window's, and the picture is one nobody else has.
            return unsafe { SetClipboardData(form.format, Some(HANDLE(picture.0))) }
                .map(drop)
                .map_err(|error| {
                    // SAFETY: Windows did not take it, so it is still ours.
                    _ = unsafe { DeleteEnhMetaFile(Some(picture)) };
                    failed(&error)
                });
        }
        let memory = filled(&form.bytes).map_err(|error| failed(&error))?;
        // SAFETY: as above, with movable memory as the call asks.
        unsafe { SetClipboardData(form.format, Some(HANDLE(memory.0))) }
            .map(drop)
            .map_err(|error| {
                // SAFETY: Windows did not take it, so it is still ours.
                _ = unsafe { GlobalFree(Some(memory)) };
                failed(&error)
            })
    }
}

impl Drop for Opened {
    fn drop(&mut self) {
        // SAFETY: `within` opened it on this thread.
        _ = unsafe { CloseClipboard() };
    }
}

/// Movable memory that holds `bytes`, and never nothing: Windows takes a form
/// with no memory as one its app has still to give.
fn filled(bytes: &[u8]) -> windows::core::Result<HGLOBAL> {
    // SAFETY: the call takes a size.
    let memory = unsafe { GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, bytes.len().max(1)) }?;
    // SAFETY: the memory was made just above.
    let start = unsafe { GlobalLock(memory) }.cast::<u8>();
    if start.is_null() {
        let error = windows::core::Error::from_thread();
        // SAFETY: nobody else has it.
        _ = unsafe { GlobalFree(Some(memory)) };
        return Err(error);
    }
    // SAFETY: the memory is as long as `bytes` or longer, locked, and new, so
    // the two do not overlap.
    unsafe { start.copy_from_nonoverlapping(bytes.as_ptr(), bytes.len()) };
    // SAFETY: locked just above; see `bytes`.
    _ = unsafe { GlobalUnlock(memory) };
    Ok(memory)
}

/// The bytes of a picture that is drawn by its commands.
fn drawn(picture: HENHMETAFILE, most: usize) -> Result<Option<Vec<u8>>, Error> {
    // SAFETY: the clipboard is open, so the picture is alive.
    let size = unsafe { GetEnhMetaFileBits(picture, None) } as usize;
    if size > most {
        return Err(too_much());
    }
    let mut bytes = vec![0; size];
    // SAFETY: as above, with room for what the call said there is.
    let read = unsafe { GetEnhMetaFileBits(picture, Some(&mut bytes)) } as usize;
    Ok((size > 0 && read == size).then_some(bytes))
}

/// The name of a format that a program registered, or None for one of
/// Windows' own.
pub(super) fn name(format: u32) -> Option<String> {
    let mut name = [0; 128];
    // SAFETY: the call writes at most the slice.
    let length = unsafe { GetClipboardFormatNameW(format, &mut name) };
    let length = usize::try_from(length).ok().filter(|&length| length > 0)?;
    name.get(..length).map(String::from_utf16_lossy)
}

/// Whether `format` is there. Needs nothing opened.
pub(super) fn has(format: u32) -> bool {
    // SAFETY: the call takes a number.
    unsafe { IsClipboardFormatAvailable(format) }.is_ok()
}

/// How often the clipboard of this window station changed.
pub(crate) fn sequence() -> u32 {
    // SAFETY: the call takes nothing.
    unsafe { GetClipboardSequenceNumber() }
}

pub(super) fn too_much() -> Error {
    Error::new(
        ErrorCode::Refused,
        "what the person copied is too large to be put back afterwards, so it was left alone",
    )
}

fn busy(why: &str) -> Error {
    Error::new(
        ErrorCode::Io,
        format!("another program keeps the clipboard open: {why}"),
    )
}

fn failed(error: &windows::core::Error) -> Error {
    Error::new(ErrorCode::Io, format!("the clipboard failed: {error}"))
}
