//! The front, for a test that posts real input and so needs its window
//! there: on GitHub's runner a window a test starts is behind another.
//!
//! It is asked for as a drive session asks, with `window front` and the
//! setting `drive.front_tap` on. Where Windows refuses the front, that line
//! presses and lets go of Ctrl once, in whatever window is in front then
//! (see `window_front.rs`). It posts no other input and leaves the pointer
//! where it is.

use offhand_core::actions::parse_batch;
use offhand_core::config::{Actions, Drive, Limits};
use offhand_core::modes::Mode;
use offhand_core::platform::{Platform, WindowHandle};
use offhand_core::safety::RiskRules;
use offhand_core::session::Session;
use offhand_windows::WindowsPlatform;
use windows::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetForegroundWindow};

/// A drive session on `window` whose `window front` may press its one key.
pub fn drive_session(window: WindowHandle) -> Session {
    let rules = RiskRules::new(&[], &[], &[]).expect("no rules are valid rules");
    let session = Session::unbound(Mode::Drive, rules, Limits::default(), Actions::default());
    // Windows does not give the front to a program in the background, as
    // a test is after other tests, without a key.
    let drive = Drive {
        front_tap: true,
        ..Drive::default()
    };
    let mut session = session.with_person(&drive);
    session.bind(window).expect("the session had none");
    session
}

/// Brings `window` to the front with the `window front` of such a session.
/// Says how the line went.
pub fn to_the_front(platform: &mut WindowsPlatform, window: WindowHandle) -> String {
    let mut session = drive_session(window);
    let number = session.observe(platform).expect("the window is read").0;
    let front = parse_batch("window front", 10).expect("the line parses");
    let came = session.run(platform, number, &front);
    let stopped = came.expect("the batch runs").stopped;
    stopped.map_or_else(
        || "ran".to_owned(),
        |stop| format!("stopped: {}", stop.error),
    )
}

/// Brings `window` to the front and says, for the line a test prints, how
/// `window front` went and what was in front before it.
pub fn brought_forward(platform: &mut WindowsPlatform, window: WindowHandle) -> String {
    let before = in_front_now(platform, window);
    let said = to_the_front(platform, window);
    format!("window front said {said}; in front before it: {before}")
}

/// What is in front now, for the line a test prints.
pub fn in_front_now(platform: &mut WindowsPlatform, ours: WindowHandle) -> String {
    let other = in_its_place(platform, ours);
    other.unwrap_or_else(|| "the test's own window".to_owned())
}

/// What `in_its_place` says where Windows has nothing in front.
pub const NO_WINDOW: &str = "no window";

/// What Windows has in front at this moment in place of `ours`, and `None`
/// while `ours` is in front: a window of an app by that app's name, or one
/// the listing leaves out by its class. Never a title, which may be a
/// person's.
pub fn in_its_place(platform: &mut WindowsPlatform, ours: WindowHandle) -> Option<String> {
    // SAFETY: the call takes no argument.
    let front = unsafe { GetForegroundWindow() };
    let handle = front.0 as usize as u64;
    if handle == ours.0 {
        return None;
    }
    if handle == 0 {
        return Some(NO_WINDOW.to_owned());
    }
    let listed = platform.windows().expect("the open windows can be listed");
    if let Some(window) = listed.iter().find(|window| window.handle.0 == handle) {
        return Some(format!("a window of {}", window.app));
    }
    let mut class = [0_u16; 64];
    // SAFETY: the slice is live for the call, which writes no more than its
    // length into it.
    let length = unsafe { GetClassNameW(front, &mut class) } as usize;
    let class = String::from_utf16_lossy(&class[..length.min(class.len())]);
    Some(format!(
        "a window the listing leaves out, of the class {class:?}"
    ))
}
