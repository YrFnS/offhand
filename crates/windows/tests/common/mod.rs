//! What the desktop tests share: a Character Map of their own to act on.
//!
//! A test starts Character Map, touches that one window through
//! accessibility only, and stops the process it started. Nothing here
//! brings a window to the front but `front`, which is for the tests that
//! post real input: any other test that needs its window there says which
//! half it ran and skips the other.

// Not every test that shares a Character Map brings it to the front.
#[allow(dead_code)]
pub mod front;

use std::process::{Child, Command};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::error::Error;
use offhand_core::perception::Role;
use offhand_core::platform::{ElementAction, Platform, RawElement, Window, WindowHandle};
use offhand_windows::WindowsPlatform;

const PATIENCE: Duration = Duration::from_secs(10);
/// The text field of Character Map, by its English name.
pub const FIELD: &str = "Characters to copy :";

/// Held by each test, so no test takes another's Character Map.
static DESKTOP: Mutex<()> = Mutex::new(());

/// Character Map, stopped when the test ends, however it ends.
pub struct CharacterMap {
    process: Child,
    pub window: WindowHandle,
}

impl Drop for CharacterMap {
    fn drop(&mut self) {
        _ = self.process.kill();
        _ = self.process.wait();
    }
}

/// The probe of issue #211: steps on stderr, and what is in front.
#[allow(dead_code)]
#[path = "../probe/mod.rs"]
pub mod probe;

/// Asks again until `ask` answers or patience runs out.
#[track_caller]
pub fn wait_for<T>(mut ask: impl FnMut() -> Option<T>) -> Option<T> {
    let (asked, began) = (std::panic::Location::caller(), Instant::now());
    let deadline = began + PATIENCE;
    loop {
        let answer = ask();
        if answer.is_some() || Instant::now() > deadline {
            if answer.is_none() {
                let waited = began.elapsed();
                probe::step(&format!("the wait at {asked} gave up after {waited:.1?}"));
            }
            return answer;
        }
        sleep(Duration::from_millis(100));
    }
}

/// The desktop, for one test at a time.
pub fn desktop() -> (MutexGuard<'static, ()>, WindowsPlatform) {
    let alone = DESKTOP.lock().unwrap_or_else(PoisonError::into_inner);
    let platform = WindowsPlatform::new(Duration::from_secs(5));
    (alone, platform.expect("UI Automation starts on a desktop"))
}

pub fn windows(platform: &mut WindowsPlatform) -> Vec<Window> {
    platform.windows().expect("the open windows can be listed")
}

/// The window in front, if it is one a person could switch to.
pub fn front(platform: &mut WindowsPlatform) -> Option<WindowHandle> {
    let focused = windows(platform).into_iter().find(|window| window.focused);
    focused.map(|window| window.handle)
}

/// Whether `character_map` is in front, which the half of a test named
/// `half` needs. Prints whether that half runs.
pub fn in_front(platform: &mut WindowsPlatform, character_map: &CharacterMap, half: &str) -> bool {
    // A window that is going to come to the front does so within a moment.
    let comes = |_| {
        let is = front(platform) == Some(character_map.window);
        is || {
            sleep(Duration::from_millis(100));
            false
        }
    };
    let is = (0..20).any(comes);
    let outcome = if is { "RAN" } else { "SKIPPED" };
    println!("{outcome} (Character Map in front: {is}): {half}");
    is
}

pub fn start(platform: &mut WindowsPlatform) -> CharacterMap {
    let before: Vec<WindowHandle> = windows(platform).iter().map(|w| w.handle).collect();
    let mut process = Command::new("charmap.exe")
        .spawn()
        .expect("Windows ships Character Map");
    let is_new = |window: &Window| {
        window.app.eq_ignore_ascii_case("charmap") && !before.contains(&window.handle)
    };
    let Some(window) = wait_for(|| windows(platform).into_iter().find(is_new)) else {
        _ = process.kill();
        panic!("Character Map opens a window");
    };
    CharacterMap {
        process,
        window: window.handle,
    }
}

pub fn read(platform: &mut WindowsPlatform, of: &CharacterMap) -> RawElement {
    let root = platform.snapshot(of.window);
    root.expect("Character Map's window can be read")
}

pub fn all(root: &RawElement) -> Vec<&RawElement> {
    let mut found = vec![root];
    for child in &root.children {
        found.extend(all(child));
    }
    found
}

pub fn find<'a>(root: &'a RawElement, role: Role, name: &str) -> &'a RawElement {
    let named = |element: &&RawElement| element.role == role && element.name == name;
    let found = all(root).into_iter().find(named);
    found.unwrap_or_else(|| panic!("Character Map has a {role:?} named {name:?}"))
}

/// Acts, and prints how long it took and whether the window in front is
/// still the same one.
pub fn act(
    platform: &mut WindowsPlatform,
    on: &RawElement,
    action: ElementAction,
) -> Result<(), Error> {
    let before = front(platform);
    let started = Instant::now();
    let result = platform.act(on.handle, &action);
    let millis = started.elapsed().as_secs_f64() * 1000.0;
    let stayed = front(platform) == before;
    let outcome = result.as_ref().map_err(|error| error.code.as_str());
    println!(
        "{action:?} on {:?} {:?}: {millis:.1} ms, {outcome:?}, window in front stayed: {stayed}",
        on.role, on.name
    );
    result
}
