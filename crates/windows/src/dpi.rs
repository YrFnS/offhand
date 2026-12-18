//! This process's DPI awareness, which decides the pixels Windows reports
//! a window's place in.

use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};

/// Makes the process per-monitor DPI aware (version 2) when nothing has
/// chosen its awareness yet, so that window bounds and element bounds are
/// both in physical pixels on a scaled display. A process whose awareness
/// is already set, by its manifest or an earlier call, keeps it.
pub(crate) fn make_aware() {
    // shortcut: Windows 10 before 1703 has no version 2 and stays unaware;
    // fall back to version 1 if offhand must run there.
    // SAFETY: the call takes a constant and no pointer. It fails when the
    // awareness is already set, which leaves the process as it was.
    _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
}
