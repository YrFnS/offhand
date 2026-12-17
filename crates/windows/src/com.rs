//! COM on the calling thread, for as long as the platform lives.

use windows::Win32::Foundation::RPC_E_CHANGED_MODE;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
use windows::core::Result;

/// Keeps COM initialised on the thread that made it.
pub(crate) struct ComApartment {
    /// True when `new` initialised COM, so `drop` must balance it.
    owned: bool,
}

impl ComApartment {
    pub(crate) fn new() -> Result<Self> {
        // SAFETY: the call takes no pointer and is valid on any thread.
        let result = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        // The thread already runs COM in its other mode. UI Automation works
        // there too, and that initialisation is not ours to undo.
        if result == RPC_E_CHANGED_MODE {
            return Ok(Self { owned: false });
        }
        result.ok()?;
        Ok(Self { owned: true })
    }
}

impl Drop for ComApartment {
    fn drop(&mut self) {
        if self.owned {
            // SAFETY: this balances the successful `CoInitializeEx` in `new`
            // on the same thread: the platform that holds `self` holds COM
            // objects, so it cannot move to another thread.
            unsafe { CoUninitialize() };
        }
    }
}
