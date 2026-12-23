//! The platform on a real X server. Ignored by default; run under a
//! private virtual server with a session bus and a runtime directory of
//! their own, so that nothing shows on a desktop and no bus of a desktop is
//! asked:
//! `env XDG_RUNTIME_DIR="$(mktemp -d)" GSETTINGS_BACKEND=memory xvfb-run -a
//! dbus-run-session -- cargo test -p offhand-linux --lib -- --ignored
//! --nocapture`.
//! The runtime directory matters on a desktop: the accessibility bus that
//! the new session bus starts binds `$XDG_RUNTIME_DIR/at-spi/bus_0`, and
//! with the desktop's own directory it takes that socket from the
//! desktop's accessibility bus, which is then dead until it is started
//! again. The memory backend keeps a setting a test changes out of the
//! person's own settings file.
//! It needs `openbox`, `gtk3-demo`, the accessibility bus and `xprop`
//! (Debian: `openbox`, `gtk-3-examples`, `at-spi2-core`, `dbus`,
//! `x11-utils`).
//!
//! The first test starts a window manager, when the display has none, and
//! one GTK demo window, reads what the listings say of that window and
//! stops the processes it started, by the ids it started them under. The
//! demo is told to use X11 only, so it opens on the display `DISPLAY`
//! names and never on a Wayland desktop. Nothing is done to the window.

use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::Role;
use offhand_core::platform::{App, Platform, Window, WindowHandle};
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _};

use crate::x11::Desktop;
use crate::{LinuxPlatform, window_list};

pub(crate) const PATIENCE: Duration = Duration::from_secs(20);
const DEMO: &str = "gtk3-demo";

/// The tests that start programs on the display take turns: each counts
/// the windows of the programs it started.
static TURN: Mutex<()> = Mutex::new(());

pub(crate) fn turn() -> MutexGuard<'static, ()> {
    TURN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Set where the display is a virtual X server with openbox, as in CI:
/// what that pair gives, the keyboard for the demo window, must then be
/// seen, and a test fails where it would print `NOT VERIFIED`. A primary
/// display and a scale other than 100% it does not give: those two stay
/// `NOT VERIFIED` there.
const REQUIRED: &str = "OFFHAND_REQUIRE_DISPLAY";

pub(crate) fn required() -> bool {
    std::env::var_os(REQUIRED).is_some()
}

/// A program this test started, stopped when the test ends, however it
/// ends.
pub(crate) struct Started(pub(crate) Child);

impl Drop for Started {
    fn drop(&mut self) {
        _ = self.0.kill();
        _ = self.0.wait();
    }
}

fn start(program: &str) -> Started {
    start_with(program, &[])
}

pub(crate) fn start_with(program: &str, arguments: &[&str]) -> Started {
    let started = Command::new(program)
        .args(arguments)
        .env("GDK_BACKEND", "x11")
        .env_remove("WAYLAND_DISPLAY")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    Started(started.unwrap_or_else(|error| panic!("{program} starts: {error}")))
}

/// Asks again until `ask` answers or patience runs out.
pub(crate) fn wait_for<T>(mut ask: impl FnMut() -> Option<T>) -> Option<T> {
    let deadline = Instant::now() + PATIENCE;
    loop {
        let answer = ask();
        if answer.is_some() || Instant::now() > deadline {
            return answer;
        }
        sleep(Duration::from_millis(100));
    }
}

/// The window `pick` picks, once two listings in a row, a tenth of a second
/// apart, give it the same: a window that has just opened or moved is
/// listed while its app or the window manager still settles it, as a demo
/// window listed 402 pixels wide and 469 a moment later was. None when
/// patience runs out first.
pub(crate) fn settled(
    platform: &mut LinuxPlatform,
    pick: impl Fn(&Window) -> bool,
) -> Option<Window> {
    let mut last: Option<Window> = None;
    wait_for(|| {
        let now = platform.windows().ok()?.into_iter().find(&pick);
        if now.is_none() {
            on_its_own(platform, &pick);
        }
        let agree = now.is_some() && now == last;
        last = now;
        agree.then(|| last.clone()).flatten()
    })
}

/// `gtk3-demo` opens a demo as a dialog of its own window, and a dialog is
/// not listed. One that `pick` picks is made a window like any other: what
/// says that it is a dialog is taken off it.
fn on_its_own(platform: &mut LinuxPlatform, pick: impl Fn(&Window) -> bool) {
    let own = Desktop::open(PATIENCE).expect("a connection of the test's own");
    for main in platform.windows().unwrap_or_default() {
        for dialog in platform.owned(main.handle).unwrap_or_default() {
            let id = u32::try_from(dialog.0).expect("an X id");
            let read = window_list::read(&own, id).ok().flatten();
            if read.is_some_and(|(window, _)| pick(&window)) {
                let of = AtomEnum::WM_TRANSIENT_FOR;
                let removed = own.conn().delete_property(id, of.into());
                removed.expect("asked").check().expect("removed");
            }
        }
    }
}

pub(crate) fn platform() -> LinuxPlatform {
    LinuxPlatform::new(PATIENCE).expect("an X server answers at DISPLAY; run this under xvfb-run")
}

fn code(refused: Result<impl Sized, Error>, call: &str) -> ErrorCode {
    let Err(error) = refused else {
        panic!("{call} answers where it must refuse");
    };
    error.code
}

/// The window manager a test started, stopped when the test ends.
pub(crate) struct Manager(Started);

impl Manager {
    fn start() -> Self {
        Self(start("openbox"))
    }
}

impl Drop for Manager {
    fn drop(&mut self) {
        // One that ended itself found another: the display's own.
        if !matches!(self.0.0.try_wait(), Ok(None)) {
            return;
        }
        _ = self.0.0.kill();
        _ = self.0.0.wait();
        // A stopped window manager leaves its list of windows on the root
        // window, and the next test would take the display for a managed
        // one and open its window before a window manager is there.
        let listed = ["-root", "-remove", "_NET_CLIENT_LIST"];
        _ = Command::new("xprop").args(listed).status();
    }
}

/// A window manager for the display, when it has none: a display with no
/// window manager has no list of windows.
pub(crate) fn window_manager(platform: &mut LinuxPlatform) -> Option<Manager> {
    let started = platform.windows().is_err().then(Manager::start);
    let managed = wait_for(|| platform.windows().ok());
    managed.expect("the window manager publishes its list of windows");
    started
}

#[test]
#[ignore = "starts a window manager and a GTK demo on the X display"]
fn the_demo_window_is_listed_with_its_app_and_only_its_handle_is_taken() {
    let _turn = turn();
    let mut platform = platform();
    // A display with no window manager has no list of windows.
    let window_manager = match platform.windows() {
        Ok(_) => None,
        Err(error) => {
            assert_eq!(error.code, ErrorCode::Unsupported, "{error}");
            println!("RAN: with no window manager, listing answers unsupported: {error}");
            Some(Manager::start())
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

    // A listed window is let through: its elements are read, and so is the
    // one that has the keyboard, whichever it is.
    let read = platform.snapshot(handle);
    assert_eq!(read.expect("the listed window is read").role, Role::Window);
    platform
        .focused(handle)
        .expect("the listed window's keyboard is read");
    // An id the listing did not give out names nothing.
    for unlisted in [0, u64::from(u32::MAX), u64::from(u32::MAX) + 1, u64::MAX] {
        let refused = platform.snapshot(WindowHandle(unlisted));
        assert_eq!(code(refused, "snapshot"), ErrorCode::StaleRef, "{unlisted}");
    }
    println!("RAN: the listed handle is let through and read, four unlisted ones are stale_ref");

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
    let read = platform.snapshot(handle);
    read.expect("the window of the new listing is read");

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
