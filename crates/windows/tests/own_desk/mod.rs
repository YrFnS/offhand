//! What the tests of the agent's own desktop ask Windows and a snapshot:
//! which window the person has in front, which desktops there are, whether
//! a process still runs, and where an element is in a tree.

use std::process::Command;
use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::perception::Role;
use offhand_core::platform::RawElement;
use windows::Win32::Foundation::LPARAM;
use windows::Win32::System::StationsAndDesktops::{EnumDesktopsW, GetProcessWindowStation};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
use windows::core::{BOOL, PCWSTR};

/// The probe of issue #211: steps on stderr, and what is in front.
#[allow(dead_code)]
#[path = "../probe/mod.rs"]
pub mod probe;

/// Asks again until `ask` answers or ten seconds have passed.
#[track_caller]
pub fn wait_for<T>(mut ask: impl FnMut() -> Option<T>) -> Option<T> {
    let (asked, began) = (std::panic::Location::caller(), Instant::now());
    let deadline = began + Duration::from_secs(10);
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

/// What a thread on the person's desktop answers: a thread started here is
/// on it, while the thread of a test is on the desktop it made.
pub fn on_the_persons_desktop<T: Send + 'static>(ask: impl FnOnce() -> T + Send + 'static) -> T {
    let asked = std::thread::spawn(ask).join();
    asked.expect("the thread on the person's desktop answers")
}

/// The person's window in front, and the process that made it, which
/// says whose window came forward when a test fails on it: a person who
/// changes windows while a test runs fails it too.
pub fn in_front() -> (usize, u32) {
    on_the_persons_desktop(|| {
        let mut process = 0_u32;
        // SAFETY: the first call takes no argument; the pointer is to
        // `process`, which the second fills, or leaves for no window.
        let window = unsafe {
            let window = GetForegroundWindow();
            GetWindowThreadProcessId(window, Some(&raw mut process));
            window
        };
        (window.0 as usize, process)
    })
}

/// Holds the person's window in front to `before`.
pub fn same_front(before: (usize, u32)) {
    let now = in_front();
    assert_eq!(
        now,
        before,
        "the person's window in front changed (window, process that made it); this test is \
         process {}",
        std::process::id()
    );
}

/// The name of every desktop of the window station this test runs in.
pub fn desktops() -> Vec<String> {
    unsafe extern "system" fn note(name: PCWSTR, names: LPARAM) -> BOOL {
        // SAFETY: `names` is the pointer `desktops` gave the call below,
        // to a vector that outlives it, and Windows gives a name that
        // ends in a zero.
        unsafe {
            let names = &mut *(names.0 as *mut Vec<String>);
            names.push(name.to_string().unwrap_or_default());
        }
        true.into()
    }
    let mut names: Vec<String> = Vec::new();
    // SAFETY: the first call takes no argument. `note` is called only
    // during the second, with the pointer to `names` given here. The
    // station is named: with none, Windows lists the stations instead.
    unsafe {
        let station = GetProcessWindowStation().expect("the process has a window station");
        EnumDesktopsW(Some(station), Some(note), LPARAM(&raw mut names as isize))
    }
    .expect("Windows lists the desktops");
    names
}

/// Whether the process `pid` is still there.
pub fn runs(pid: u32) -> bool {
    let asked = Command::new("tasklist")
        .args(["/FI", &format!("PID eq {pid}"), "/NH", "/FO", "CSV"])
        .output()
        .expect("Windows ships tasklist");
    String::from_utf8_lossy(&asked.stdout).contains(&format!("\"{pid}\""))
}

pub fn all(root: &RawElement) -> Vec<&RawElement> {
    let mut found = vec![root];
    for child in &root.children {
        found.extend(all(child));
    }
    found
}

pub fn find(root: &RawElement, role: Role, name: &str) -> RawElement {
    let named = |element: &&RawElement| element.role == role && element.name == name;
    let found = all(root).into_iter().find(named).cloned();
    found.unwrap_or_else(|| panic!("Character Map has a {role:?} named {name:?}"))
}
