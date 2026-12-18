//! What `WindowsPlatform::new` does to a process that already chose its DPI
//! awareness: nothing. Ignored by default, as it needs a desktop session;
//! run by hand with `cargo test -p offhand-windows -- --ignored`. It starts
//! nothing and touches no window.
//!
//! A process chooses its awareness once, so this file holds one test.

#![cfg(windows)]

use std::time::Duration;

use offhand_windows::WindowsPlatform;
use windows::Win32::UI::HiDpi::{
    AreDpiAwarenessContextsEqual, DPI_AWARENESS_CONTEXT_SYSTEM_AWARE, GetThreadDpiAwarenessContext,
    SetProcessDpiAwarenessContext,
};

#[test]
#[ignore = "needs a desktop session"]
fn a_process_that_chose_its_awareness_keeps_it() {
    // SAFETY: the call takes a constant and no pointer.
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_SYSTEM_AWARE) }.unwrap();

    WindowsPlatform::new(Duration::from_secs(5)).unwrap();

    // SAFETY: both calls take values and no pointer.
    let kept = unsafe {
        AreDpiAwarenessContextsEqual(
            GetThreadDpiAwarenessContext(),
            DPI_AWARENESS_CONTEXT_SYSTEM_AWARE,
        )
    };
    assert!(kept.as_bool());
}
