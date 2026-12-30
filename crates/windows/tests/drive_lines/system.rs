//! The cases of `drive_lines.rs` that have to do with the system and not
//! with one window: a click and a right click while the system's mouse
//! buttons are swapped, and the logo key.
//!
//! The buttons are swapped with `SwapMouseButton` for those two lines and
//! put back as the person had them once they are done, also when a line
//! panics. A test that is killed in between leaves them swapped: the mouse
//! settings of Windows put them back.
//!
//! The logo key acts on the desktop, so few combinations are run. Two are
//! ones the default risk rules ask about, and this session may put no
//! question to anybody. Two act on the window in front, which is the
//! test's own, and undo each other: with the up arrow Windows maximizes it,
//! with the down arrow it is as before. Each prints what the line answered
//! and how the window reads. No combination that opens something of the
//! system's is run, and none is held to an outcome.

use std::thread::sleep;
use std::time::Duration;

use offhand_core::platform::{Platform, WindowState};
use windows::Win32::UI::Input::KeyboardAndMouse::SwapMouseButton;
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_SWAPBUTTON};

use super::Desk;

/// Whether the system's mouse buttons are swapped right now.
fn swapped_now() -> bool {
    // SAFETY: the call takes an index by value and no pointer.
    unsafe { GetSystemMetrics(SM_SWAPBUTTON) != 0 }
}

/// The mouse buttons as the person had them, put back when dropped.
struct Buttons(bool);

impl Drop for Buttons {
    fn drop(&mut self) {
        // SAFETY: the call takes a flag by value and no pointer.
        _ = unsafe { SwapMouseButton(self.0) };
    }
}

/// A click and a right click on the pad while the system's mouse buttons
/// are swapped. The pad tells which button reached it, as Windows names it
/// to an app: `Left` is the one a person clicks with, which is then the
/// mouse's right one.
pub fn swapped(desk: &mut Desk) {
    let case = "with the system's mouse buttons swapped";
    // SAFETY: the call takes a flag by value and no pointer, and answers
    // how the buttons were.
    let was = unsafe { SwapMouseButton(true) }.as_bool();
    let back = Buttons(was);
    if !swapped_now() {
        println!(
            "NOT VERIFIED: {case}: Windows was asked to swap them and says they are not, so no \
             line ran"
        );
        return;
    }
    for (button, which) in [("a click", ""), ("a right click", " right")] {
        desk.noted(&format!("{button} {case}"), |look| {
            format!("click {}{which}", look.id("Pad"))
        });
    }
    drop(back);
    println!(
        "RAN: {case}: they were swapped for those two lines; swapped before them: {was}, and \
         now: {}",
        swapped_now()
    );
}

fn state(desk: &mut Desk) -> Option<WindowState> {
    let read = desk.platform.window(desk.window, None);
    read.ok().map(|placed| placed.state)
}

/// The logo key in four `key` lines, each in a session of its own, and how
/// the window reads after each.
pub fn logo(desk: &mut Desk) {
    let mut reads = state(desk);
    for keys in ["win+shift+q", "win+enter", "win+up", "win+down"] {
        let case = &format!("the logo key in {keys}");
        // From a window that is not maximized, it would minimize it.
        if keys == "win+down" && reads != Some(WindowState::Maximized) {
            println!(
                "NOT VERIFIED: {case}: `key {keys}` was not run: it is there to undo a maximize, \
                 and the window reads {reads:?}"
            );
            continue;
        }
        let Some(mut session) = desk.begin(case) else {
            continue;
        };
        let look = desk.look(&mut session);
        if !desk.runs(&mut session, &look, case, &format!("key {keys}")) {
            continue;
        }
        // What Windows does with it, if anything, shows within a moment.
        let was = reads;
        _ = (0..10).any(|_| {
            sleep(Duration::from_millis(200));
            state(desk) != was
        });
        reads = state(desk);
        let paused = if session.paused() {
            "; the session is paused now"
        } else {
            ""
        };
        println!(
            "RAN: {case}: `key {keys}` -> the window read {was:?} and reads {reads:?}{paused}"
        );
    }
}
