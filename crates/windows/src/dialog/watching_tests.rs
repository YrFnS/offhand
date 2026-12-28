//! The person's pointer, read from a thread that stays on the person's
//! desktop while a test shows the question. It only reads.

use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{JoinHandle, sleep, spawn};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::RECT;
use windows::Win32::UI::WindowsAndMessaging::{
    CURSORINFO, GUI_INMENUMODE, GUI_INMOVESIZE, GUI_POPUPMENUMODE, GUI_SYSTEMMENUMODE,
    GUITHREADINFO, GetClipCursor, GetCursorInfo, GetGUIThreadInfo, IDC_HELP, IDC_SIZEALL,
    IDC_SIZENESW, IDC_SIZENS, IDC_SIZENWSE, IDC_SIZEWE, LoadCursorW,
};

use crate::own_desktop_tests::{desktop_of, this_thread};

/// The modes of Windows' own a thread can be in: moving or sizing a
/// window, and a menu.
pub(super) const MODES: u32 =
    GUI_INMOVESIZE.0 | GUI_INMENUMODE.0 | GUI_SYSTEMMENUMODE.0 | GUI_POPUPMENUMODE.0;

/// What a thread on the person's desktop reads of the pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Pointer {
    pub(super) at: (i32, i32),
    /// The handle of its shape, and whether that is one of Windows' shapes
    /// for moving, sizing or asking for help.
    pub(super) shape: usize,
    pub(super) moving: bool,
    /// The rectangle it is held to.
    pub(super) held_to: (i32, i32, i32, i32),
    /// In the thread of the window in front: the window that has the mouse,
    /// and its modes.
    pub(super) captured: usize,
    pub(super) modes: u32,
}

fn pointer() -> Pointer {
    let mut cursor = CURSORINFO {
        cbSize: size_of::<CURSORINFO>() as u32,
        ..CURSORINFO::default()
    };
    let mut clip = RECT::default();
    let mut front = GUITHREADINFO {
        cbSize: size_of::<GUITHREADINFO>() as u32,
        ..GUITHREADINFO::default()
    };
    let shapes = [
        IDC_SIZEALL,
        IDC_SIZENS,
        IDC_SIZEWE,
        IDC_SIZENWSE,
        IDC_SIZENESW,
        IDC_HELP,
    ];
    // SAFETY: each pointer is to a local the call fills, the first and the
    // third with their size in their first field; a call that fails leaves
    // its local as it was. The shapes are Windows' own, by their numbers.
    let moving = unsafe {
        _ = GetCursorInfo(&raw mut cursor);
        _ = GetClipCursor(&raw mut clip);
        _ = GetGUIThreadInfo(0, &raw mut front);
        let is = |name| LoadCursorW(None, name).is_ok_and(|shape| shape == cursor.hCursor);
        shapes.into_iter().any(is)
    };
    Pointer {
        at: (cursor.ptScreenPos.x, cursor.ptScreenPos.y),
        shape: cursor.hCursor.0 as usize,
        moving,
        held_to: (clip.left, clip.top, clip.right, clip.bottom),
        captured: front.hwndCapture.0 as usize,
        modes: front.flags.0 & MODES,
    }
}

/// Reads the pointer every few milliseconds until `stop`, from a thread
/// that stays on the person's desktop, and gives each change with its time
/// and the name of that desktop. A test that still runs after `limit` has
/// a question that Windows holds: the thread says what it read and ends
/// the test program, which is what lets the pointer go.
pub(super) fn watch(
    stop: &'static AtomicBool,
    limit: Duration,
) -> JoinHandle<(String, Vec<(u128, Pointer)>)> {
    spawn(move || {
        let started = Instant::now();
        let mut read = vec![(0, pointer())];
        while !stop.load(Ordering::Relaxed) {
            sleep(Duration::from_millis(5));
            let now = pointer();
            if read.last().is_none_or(|(_, last)| *last != now) {
                read.push((started.elapsed().as_millis(), now));
            }
            if started.elapsed() > limit {
                println!("HELD: the question did not end. The pointer, at each change:");
                for (at, pointer) in &read {
                    println!("  {at} ms: {pointer:?}");
                }
                std::process::exit(3);
            }
        }
        (desktop_of(this_thread()), read)
    })
}
