//! Whether offhand itself runs as administrator, which `offhand doctor`
//! reports. It reads offhand's own access token and nothing of any other
//! program.

use std::ffi::c_void;

use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

/// True when this process is elevated, which is what "run as
/// administrator" gives a program. None when Windows will not say.
pub fn elevated() -> Option<bool> {
    let mut token = HANDLE::default();
    // SAFETY: `GetCurrentProcess` takes nothing and returns a handle that
    // is valid for the whole life of this process, and `token` is a live
    // place for the one handle `OpenProcessToken` writes.
    unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &raw mut token) }.ok()?;
    let mut elevation = TOKEN_ELEVATION::default();
    let size = u32::try_from(size_of::<TOKEN_ELEVATION>()).ok();
    let mut written = 0;
    let read = size.map(|size| {
        let place = (&raw mut elevation).cast::<c_void>();
        // SAFETY: `token` was opened above with the right to query it.
        // `place` points to a live `TOKEN_ELEVATION`, which is what the
        // `TokenElevation` class writes, and `size` is its length, so the
        // call writes inside it. `written` is a live `u32`.
        unsafe { GetTokenInformation(token, TokenElevation, Some(place), size, &raw mut written) }
    });
    // SAFETY: `token` came from `OpenProcessToken` above and is closed once.
    _ = unsafe { CloseHandle(token) };
    read?.ok().map(|()| elevation.TokenIsElevated != 0)
}
