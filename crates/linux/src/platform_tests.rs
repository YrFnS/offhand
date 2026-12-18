//! The platform on a real X server. Ignored by default; run under a
//! private virtual server, so that nothing shows on a desktop:
//! `xvfb-run -a cargo test -p offhand-linux --lib -- --ignored --nocapture`.
//! It needs `openbox` and `gtk3-demo` (Debian: `openbox`, `gtk-3-examples`).
//!
//! The first test starts a window manager, when the display has none, and
//! one GTK demo window, reads what the listings say of that window and
//! stops the processes it started, by the ids it started them under. The
//! demo is told to use X11 only, so it opens on the display `DISPLAY`
//! names and never on a Wayland desktop. Nothing is done to the window.

use std::process::{Child, Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::{App, Platform, Window, WindowHandle};

use crate::LinuxPlatform;

const PATIENCE: Duration = Duration::from_secs(20);
const DEMO: &str = "gtk3-demo";

/// Set where the display is a virtual X server with openbox, as in CI:
/// what that pair gives, the keyboard for the demo window, must then be
/// seen, and a test fails where it would print `NOT VERIFIED`. A primary
/// display and a scale other than 100% it does not give: those two stay
/// `NOT VERIFIED` there.
const REQUIRED: &str = "OFFHAND_REQUIRE_DISPLAY";

fn required() -> bool {
    std::env::var_os(REQUIRED).is_some()
}

/// A program this test started, stopped when the test ends, however it
/// ends.
struct Started(Child);

impl Drop for Started {
    fn drop(&mut self) {
        _ = self.0.kill();
        _ = self.0.wait();
    }
}

fn start(program: &str) -> Started {
    let started = Command::new(program)
        .env("GDK_BACKEND", "x11")
        .env_remove("WAYLAND_DISPLAY")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    Started(started.unwrap_or_else(|error| panic!("{program} starts: {error}")))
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

fn platform() -> LinuxPlatform {
    LinuxPlatform::new(PATIENCE).expect("an X server answers at DISPLAY; run this under xvfb-run")
}

fn code(refused: Result<impl Sized, Error>, call: &str) -> ErrorCode {
    let Err(error) = refused else {
        panic!("{call} answers, and no window can be read on Linux yet");
    };
    error.code
}

#[test]
#[ignore = "starts a window manager and a GTK demo on the X display"]
fn the_demo_window_is_listed_with_its_app_and_only_its_handle_is_taken() {
    let mut platform = platform();
    // A display with no window manager has no list of windows.
    let window_manager = match platform.windows() {
        Ok(_) => None,
        Err(error) => {
            assert_eq!(error.code, ErrorCode::Unsupported, "{error}");
            println!("RAN: with no window manager, listing answers unsupported: {error}");
            Some(start("openbox"))
        }
    };
    let managed = wait_for(|| platform.windows().ok());
    managed.expect("the window manager publishes its list of windows");

    let demo = start(DEMO);
    let pid = demo.0.id();
    let own = |platform: &mut LinuxPlatform| {
        let apps: Vec<App> = platform.apps().expect("the running apps can be listed");
        apps.into_iter().find(|app| app.pid == pid)
    };
    let app = wait_for(|| own(&mut platform));
    let app = app.expect("the demo this test started is listed by its process id");
    assert_eq!(app.name, DEMO);
    assert_eq!(app.windows, 1);
    println!(
        "RAN: the demo is listed as {:?} pid {} windows {}",
        app.name, app.pid, app.windows
    );

    let windows: Vec<Window> = platform.windows().unwrap();
    let demos: Vec<&Window> = windows.iter().filter(|window| window.app == DEMO).collect();
    let [window] = demos[..] else {
        panic!("one window is listed under {DEMO:?}, not {}", demos.len());
    };
    assert!(!window.title.is_empty());
    let (bounds, handle) = (window.bounds, window.handle);
    assert!(bounds.width > 0 && bounds.height > 0, "{bounds:?}");
    // Its corner is a point of the desktop: on one of the displays.
    let displays = platform.displays().unwrap();
    let on = |display: &offhand_core::platform::Display| {
        let (across, down) = (bounds.x - display.bounds.x, bounds.y - display.bounds.y);
        (0..i64::from(display.bounds.width)).contains(&across.into())
            && (0..i64::from(display.bounds.height)).contains(&down.into())
    };
    assert!(displays.iter().any(on), "{bounds:?} is on no display");
    println!(
        "RAN: its window {} is listed with the title {:?} at {},{} {}x{}, on a display",
        handle.0, window.title, bounds.x, bounds.y, bounds.width, bounds.height
    );
    // A window manager gives a new window the keyboard a moment after it
    // lists it.
    let has_keyboard = |platform: &mut LinuxPlatform| {
        let mut windows = platform.windows().ok()?.into_iter();
        let shown = windows.find(|window| window.handle == handle)?;
        shown.focused.then_some(())
    };
    if wait_for(|| has_keyboard(&mut platform)).is_some() {
        println!("RAN: it has the keyboard, and the listing says so");
    } else {
        assert!(
            !required(),
            "the window manager did not give the demo the keyboard, and {REQUIRED} is set"
        );
        println!("NOT VERIFIED: focus: the window manager did not give the demo the keyboard");
    }

    // A listed window is let through, to a platform that reads none yet.
    assert_eq!(
        code(platform.snapshot(handle), "snapshot"),
        ErrorCode::Unsupported
    );
    assert_eq!(
        code(platform.focused(handle), "focused"),
        ErrorCode::Unsupported
    );
    // An id the listing did not give out names nothing.
    for unlisted in [0, u64::from(u32::MAX), u64::from(u32::MAX) + 1, u64::MAX] {
        let refused = platform.snapshot(WindowHandle(unlisted));
        assert_eq!(code(refused, "snapshot"), ErrorCode::StaleRef, "{unlisted}");
    }
    println!("RAN: the listed handle is let through, and four unlisted ones are stale_ref");

    platform.hand_to_another(handle);
    assert_eq!(
        code(platform.snapshot(handle), "snapshot"),
        ErrorCode::StaleRef
    );
    assert_eq!(
        code(platform.focused(handle), "focused"),
        ErrorCode::StaleRef
    );
    println!("RAN: a handle whose id went to a window of a later process is stale_ref");
    // A new listing is the truth for the handles it holds.
    platform.windows().unwrap();
    assert_eq!(
        code(platform.snapshot(handle), "snapshot"),
        ErrorCode::Unsupported
    );

    drop(demo);
    let gone = wait_for(|| own(&mut platform).is_none().then_some(()));
    assert!(gone.is_some(), "a stopped app is still listed");
    // The handle is of the latest listing still, and its window is gone.
    assert_eq!(
        code(platform.snapshot(handle), "snapshot"),
        ErrorCode::StaleRef
    );
    println!("RAN: once stopped, the demo is no longer listed and its handle is stale_ref");
    drop(window_manager);
}

#[test]
#[ignore = "lists the displays of the X display"]
fn displays_are_numbered_from_one() {
    let displays = platform().displays().unwrap();
    assert!(!displays.is_empty());
    for (place, display) in displays.iter().enumerate() {
        assert_eq!(display.number as usize, place + 1);
        let bounds = display.bounds;
        assert!(bounds.width > 0 && bounds.height > 0, "{bounds:?}");
        assert!(display.scale_percent > 0);
        println!(
            "RAN: display {} is listed at {},{} {}x{} scale {}% primary {}",
            display.number,
            bounds.x,
            bounds.y,
            bounds.width,
            bounds.height,
            display.scale_percent,
            display.primary
        );
    }
    let primary = displays.iter().filter(|display| display.primary).count();
    assert!(primary <= 1, "{primary} displays are called primary");
    if primary == 0 {
        println!("NOT VERIFIED: a primary display: this X server calls none primary");
    }
    if displays.len() == 1 {
        println!("NOT VERIFIED: the order of several displays: this X server has one");
    }
    if displays.iter().all(|display| display.scale_percent == 100) {
        println!("NOT VERIFIED: a scale other than 100%: this X server sets no Xft.dpi");
    }
}
