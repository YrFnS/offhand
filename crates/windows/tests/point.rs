//! What Windows says of a screen point of one window, on the real desktop.
//! Ignored by default; run by hand:
//! `cargo test -p offhand-windows --test point -- --ignored --nocapture`.
//!
//! The test starts its own Character Map, finds its window by the id of
//! that process, and reads that window only. It brings that window to the
//! front as a drive session does, with `window front`: on GitHub's runner
//! another window covered all of it. Where Windows refuses the front, that
//! line presses and lets go of Ctrl once, in whatever window is in front
//! then (`drive.front_tap`, see `window_front.rs`). It posts no other input
//! and leaves the pointer where it is. Where another window is on top of
//! Character Map, nothing is asked about that window. A half that could not
//! run says `NOT VERIFIED`.

#![cfg(windows)]

use std::ffi::c_void;
use std::process::{Child, Command};
use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::actions::parse_batch;
use offhand_core::config::{Actions, Drive, Limits};
use offhand_core::modes::Mode;
use offhand_core::perception::Role;
use offhand_core::platform::{Platform, RawElement, Window, WindowHandle};
use offhand_core::safety::RiskRules;
use offhand_core::session::Session;
use offhand_windows::WindowsPlatform;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;

const PATIENCE: Duration = Duration::from_secs(10);

/// A Character Map this test started, stopped when the test ends, however
/// it ends.
struct CharacterMap(Child);

impl Drop for CharacterMap {
    fn drop(&mut self) {
        _ = self.0.kill();
        _ = self.0.wait();
    }
}

/// Asks again until `ask` answers or patience runs out.
fn wait_for<T>(mut ask: impl FnMut() -> Option<T>) -> Option<T> {
    let deadline = Instant::now() + PATIENCE;
    loop {
        let answer = ask();
        if answer.is_some() || Instant::now() > deadline {
            return answer;
        }
        sleep(Duration::from_millis(100));
    }
}

/// The id of the process that made `window`.
fn process_of(window: &Window) -> u32 {
    let mut process = 0_u32;
    let hwnd = HWND(window.handle.0 as usize as *mut c_void);
    // SAFETY: the pointer is to `process`, which the call fills.
    unsafe { GetWindowThreadProcessId(hwnd, Some(&raw mut process)) };
    process
}

/// The window of the process with the id `id`, as it is listed now.
fn window_of(platform: &mut WindowsPlatform, id: u32) -> Option<Window> {
    let windows = platform.windows().expect("the open windows can be listed");
    windows.into_iter().find(|window| process_of(window) == id)
}

/// Every button at or below `node` that has a place on screen, with the
/// point in its middle.
fn buttons(node: &RawElement, found: &mut Vec<(RawElement, i32, i32)>) {
    let placed = node
        .bounds
        .filter(|bounds| bounds.width > 1 && bounds.height > 1);
    if let (Role::Button, Some(bounds)) = (node.role, placed) {
        let middle = |start: i32, size: u32| start + i32::try_from(size / 2).unwrap_or(0);
        let (x, y) = (
            middle(bounds.x, bounds.width),
            middle(bounds.y, bounds.height),
        );
        found.push((node.clone(), x, y));
    }
    for child in &node.children {
        buttons(child, found);
    }
}

/// Brings `window` to the front with the `window front` of a drive session
/// that may press its one key. Says how the line went.
fn to_the_front(platform: &mut WindowsPlatform, window: WindowHandle) -> String {
    let rules = RiskRules::new(&[], &[], &[]).expect("no rules are valid rules");
    let session = Session::unbound(Mode::Drive, rules, Limits::default(), Actions::default());
    // Windows does not give the front to a program in the background, as
    // this is after other tests, without a key.
    let drive = Drive {
        front_tap: true,
        ..Drive::default()
    };
    let mut session = session.with_person(&drive);
    session.bind(window).expect("the session had none");
    let number = session.observe(platform).expect("the window is read").0;
    let front = parse_batch("window front", 10).expect("the line parses");
    let came = session.run(platform, number, &front);
    let stopped = came.expect("the batch runs").stopped;
    stopped.map_or_else(
        || "ran".to_owned(),
        |stop| format!("stopped: {}", stop.error),
    )
}

#[test]
#[ignore = "starts Character Map on the real desktop and brings it to the front"]
fn the_element_at_a_point_is_the_one_a_snapshot_lists_there() {
    let mut platform =
        WindowsPlatform::new(Duration::from_secs(5)).expect("UI Automation starts on a desktop");
    let started = Command::new("charmap.exe").spawn();
    let character_map = CharacterMap(started.expect("Windows ships Character Map"));
    let id = character_map.0.id();
    let opened = wait_for(|| window_of(&mut platform, id)).expect("Character Map opens a window");
    let front = to_the_front(&mut platform, opened.handle);
    // A window that has just opened may still be moving into its place.
    sleep(Duration::from_millis(500));
    let window = window_of(&mut platform, id).expect("Character Map is still listed");
    let bounds = window.bounds;

    // Beside the window nothing is this window's, and nothing is asked.
    let right = i64::from(bounds.x) + i64::from(bounds.width);
    if let Ok(x) = i32::try_from(right) {
        let y = bounds.y.saturating_add(16);
        assert_eq!(platform.shows_at(window.handle, x, y), Ok(false));
        assert_eq!(platform.element_at(window.handle, x, y), Ok(None));
        println!("RAN: beside: no element of the window is at the first point right of it");
    }

    let tree = platform.snapshot(window.handle);
    let mut listed = Vec::new();
    buttons(&tree.expect("Character Map is read"), &mut listed);
    assert!(!listed.is_empty(), "Character Map has buttons");
    let (mut same, mut other, mut covered) = (Vec::new(), Vec::new(), 0);
    for (button, x, y) in &listed {
        let shows = platform.shows_at(window.handle, *x, *y);
        if !shows.expect("Windows says which window is at a point") {
            // Another window is on top there, and nothing is asked of it.
            assert_eq!(platform.element_at(window.handle, *x, *y), Ok(None));
            covered += 1;
            continue;
        }
        let at = platform.element_at(window.handle, *x, *y);
        let at = at.expect("UI Automation answers for a point of the window");
        let found = at.as_ref().map(|at| (at.role, at.name.as_str()));
        let unread = at.as_ref().is_some_and(|at| {
            at.value.is_none() && at.children.is_empty() && at.state.enabled == button.state.enabled
        });
        if found == Some((button.role, button.name.as_str())) && unread {
            same.push(button.name.as_str());
        } else {
            other.push(format!("{:?} at {x},{y}: {at:?}", button.name));
        }
    }
    assert!(other.is_empty(), "not what the snapshot lists: {other:#?}");
    if same.is_empty() {
        println!(
            "NOT VERIFIED: inside: another window covers all {covered} buttons of Character Map; \
             `window front` {front}"
        );
    } else {
        println!(
            "RAN: inside: {} of {} buttons of Character Map show, and the element at the middle \
             of each has the role, the name and the enabled state its snapshot lists: {same:?}; \
             `window front` {front}",
            same.len(),
            listed.len()
        );
    }
}
