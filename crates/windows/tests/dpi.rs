//! What `WindowsPlatform::new` does to the DPI awareness of a process that
//! has none yet. Ignored by default, as it needs a desktop session; run by
//! hand with `cargo test -p offhand-windows -- --ignored --nocapture`. It
//! starts nothing and touches no window.
//!
//! A process chooses its awareness once, so this file holds one test.

#![cfg(windows)]

use std::time::Duration;

use offhand_windows::WindowsPlatform;
use windows::Win32::UI::HiDpi::{
    AreDpiAwarenessContextsEqual, DPI_AWARENESS_CONTEXT,
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, DPI_AWARENESS_CONTEXT_UNAWARE, GetDpiForSystem,
    GetThreadDpiAwarenessContext,
};

fn awareness_is(context: DPI_AWARENESS_CONTEXT) -> bool {
    // SAFETY: both calls take values and no pointer.
    unsafe { AreDpiAwarenessContextsEqual(GetThreadDpiAwarenessContext(), context) }.as_bool()
}

#[test]
#[ignore = "needs a desktop session"]
fn a_process_with_no_awareness_becomes_per_monitor_aware() {
    assert!(
        awareness_is(DPI_AWARENESS_CONTEXT_UNAWARE),
        "a test binary starts with no awareness"
    );
    WindowsPlatform::new(Duration::from_secs(5)).unwrap();
    assert!(awareness_is(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2));

    // A second platform finds the awareness set and starts all the same.
    WindowsPlatform::new(Duration::from_secs(5)).unwrap();
    assert!(awareness_is(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2));

    // SAFETY: the call takes no argument.
    let dpi = unsafe { GetDpiForSystem() };
    println!("main display: {dpi} dots per inch, {}%", dpi * 100 / 96);
}
