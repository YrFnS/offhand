//! `window front` on the person's desktop: a Character Map of the test's
//! own is sent behind and brought to the front again, through a drive
//! session. Ignored by default, and for a person to run at their own desk,
//! hands off the mouse and the keyboard for the few seconds it takes:
//! `cargo test -p offhand-windows --test window_front -- --ignored --nocapture`.
//!
//! This test has never run: it was written where the person's desktop was
//! not to be touched, so what it prints is not known yet. It changes which
//! window is in front, twice, and when Windows refuses the first request
//! it presses and releases Ctrl once, marked as offhand's own, in whatever
//! window is in front then. It moves no pointer, types nothing, presses no
//! "Copy" and ends by stopping the Character Map it started.
//!
//! What it tells: `RAN` with whether Windows gave the front at the first
//! request, after the key, or not at all. A line that ran is held to a
//! window that reads as in front; one that did not must say `refused`.

#![cfg(windows)]

use std::process::{Child, Command};
use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::actions::{WindowChange, parse_batch};
use offhand_core::config::{Actions, Limits};
use offhand_core::error::ErrorCode;
use offhand_core::modes::Mode;
use offhand_core::platform::{Platform, Window, WindowHandle};
use offhand_core::safety::RiskRules;
use offhand_core::session::{BatchResult, Session};
use offhand_windows::WindowsPlatform;

/// Character Map, stopped when the test ends, however it ends.
struct Started(Child);

impl Drop for Started {
    fn drop(&mut self) {
        _ = self.0.kill();
        _ = self.0.wait();
    }
}

fn listed(platform: &mut WindowsPlatform) -> Vec<Window> {
    platform.windows().expect("the open windows are listed")
}

/// Observes, runs `lines` against that snapshot and prints how long they
/// took.
fn run(session: &mut Session, platform: &mut WindowsPlatform, lines: &str) -> BatchResult {
    let number = session.observe(platform).expect("the window is read").0;
    let batch = parse_batch(lines, 10).expect("the lines parse");
    let started = Instant::now();
    let ran = session.run(platform, number, &batch);
    let ran = ran.expect("the batch runs");
    let millis = started.elapsed().as_secs_f64() * 1000.0;
    let stopped = ran.stopped.as_ref().map(|stop| stop.error.to_string());
    println!("TIMING: {lines:?}: {millis:.1} ms, stopped {stopped:?}");
    ran
}

#[test]
#[ignore = "changes the window in front of the person's desktop and may press Ctrl there"]
fn a_window_behind_comes_to_the_front_or_the_answer_says_it_did_not() {
    let platform = WindowsPlatform::new(Duration::from_secs(5));
    let mut platform = platform.expect("UI Automation starts on a desktop");
    let before: Vec<WindowHandle> = listed(&mut platform).iter().map(|w| w.handle).collect();
    let process = Command::new("charmap.exe").spawn();
    let _started = Started(process.expect("Windows ships Character Map"));
    let is_new = |window: &Window| {
        window.app.eq_ignore_ascii_case("charmap") && !before.contains(&window.handle)
    };
    let deadline = Instant::now() + Duration::from_secs(10);
    let window = loop {
        if let Some(window) = listed(&mut platform).into_iter().find(is_new) {
            break window.handle;
        }
        assert!(Instant::now() < deadline, "Character Map opens a window");
        sleep(Duration::from_millis(100));
    };
    let rules = RiskRules::new(&[], &[], &[]).expect("no rules are valid rules");
    let limits = Limits::default();
    let mut session = Session::unbound(Mode::Drive, rules, limits, Actions::default());
    session.bind(window).expect("the session had none");

    // Behind: minimized, which hands the front to the next window, and
    // shown again without being activated.
    let sent = run(
        &mut session,
        &mut platform,
        "window minimize\nwindow restore",
    );
    assert_eq!(sent.stopped, None, "the window is sent behind");
    let behind = platform.window(window, None).expect("the window is read");
    if behind.front {
        println!(
            "NOT VERIFIED: Character Map is in front though it was restored without being \
             activated, so no window is behind to bring forward"
        );
        return;
    }

    // What Windows answers the request alone, which is the first thing
    // the line asks too.
    let alone = platform.window(window, Some(WindowChange::Front));
    let alone = alone.expect("the request is made").front;
    let result = run(&mut session, &mut platform, "window front");
    let now = platform.window(window, None).expect("the window is read");
    match (&result.stopped, alone) {
        (None, true) => println!("RAN: Windows gave the front at the first request, no key"),
        (None, false) => println!("RAN: Windows gave the front after the key press"),
        (Some(stop), _) => {
            assert_eq!(stop.error.code, ErrorCode::Refused, "{}", stop.error);
            println!("RAN: the window stayed behind: {}", stop.error);
        }
    }
    // No answer says "in front" that was not read back.
    assert_eq!(result.stopped.is_none(), now.front, "{now:?}");
}
