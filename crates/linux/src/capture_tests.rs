//! Pictures of a GTK demo's window on a real X server. Ignored by default;
//! `platform_tests` says how to run them and what they need.
//!
//! The demo is one the test starts, and its background is set to one
//! colour through a style sheet in a folder of the test's own. Over a
//! connection of its own the test does what the platform never does: it
//! puts a window in front of the demo's, moves the demo's window, minimises
//! it, and redirects the windows of the screen as a compositing manager
//! does. All it started and made is gone when it ends.

use std::collections::HashMap;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use std::{env, fs, process};

use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::Bounds;
use offhand_core::platform::{CaptureTarget, Captured, Platform, Window};
use x11rb::connection::{Connection, RequestConnection};
use x11rb::cookie::VoidCookie;
use x11rb::errors::ConnectionError;
use x11rb::protocol::composite::{ConnectionExt as _, Redirect};
use x11rb::protocol::xproto::{
    ClientMessageEvent, ConfigureWindowAux, ConnectionExt as _, CreateWindowAux, EventMask,
    MapState, Window as Id, WindowClass,
};

use crate::LinuxPlatform;
use crate::platform_tests::{
    PATIENCE, Started, platform, required, turn, wait_for, window_manager,
};
use crate::stacking::overlap;
use crate::x11::Desktop;

/// The colour the demo's style sheet and the tests' own windows have: each
/// of red, green and blue another number, so that two of them swapped
/// would show.
pub(crate) const GREEN: [u8; 3] = [0x12, 0xc4, 0x56];
/// The colour of the window a test puts in front of another.
pub(crate) const MAGENTA: [u8; 3] = [0xff, 0x00, 0xff];
const TITLE: &str = "Entry Buffer";

/// How many pixels of `picture` have each colour.
pub(crate) fn colours(picture: &Captured) -> HashMap<[u8; 3], usize> {
    let mut counted = HashMap::new();
    for pixel in picture.rgb.as_chunks::<3>().0 {
        *counted.entry(*pixel).or_default() += 1;
    }
    counted
}

/// True when most of `picture` is the demo's colour and none of it that
/// of the window in front.
fn is_the_demo(picture: &Captured) -> bool {
    let counted = colours(picture);
    let green = counted.get(&GREEN).copied().unwrap_or(0);
    green * 2 > picture.rgb.len() / 3 && !counted.contains_key(&MAGENTA)
}

/// The demo with one window, drawn in `GREEN` wherever it draws a
/// background, and the folder its style sheet is in.
struct Demo {
    _demo: Started,
    home: PathBuf,
}

impl Demo {
    fn start() -> Self {
        let home = format!("offhand-capture-{}", process::id());
        let home = env::temp_dir().join(home);
        let made = fs::create_dir_all(home.join("gtk-3.0"));
        made.expect("a folder for the style sheet");
        let sheet = "* { background-color: #12c456; background-image: none; }";
        fs::write(home.join("gtk-3.0/gtk.css"), sheet).expect("the style sheet");
        let started = Command::new("gtk3-demo")
            .arg("--run=entry_buffer")
            .env("GDK_BACKEND", "x11")
            .env("XDG_CONFIG_HOME", &home)
            .env_remove("WAYLAND_DISPLAY")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        Self {
            _demo: Started(started.expect("gtk3-demo starts")),
            home,
        }
    }
}

impl Drop for Demo {
    fn drop(&mut self) {
        _ = fs::remove_dir_all(&self.home);
    }
}

/// The first window `pick` picks, once the listing has one.
pub(crate) fn listed(platform: &mut LinuxPlatform, pick: impl Fn(&Window) -> bool) -> Window {
    let listed = wait_for(|| platform.windows().ok()?.into_iter().find(&pick));
    listed.unwrap_or_else(|| panic!("the window is listed: {:?}", platform.windows()))
}

pub(crate) fn take(platform: &mut LinuxPlatform, window: &Window) -> Result<Captured, Error> {
    platform.capture(CaptureTarget::Window(window.handle))
}

/// The picture of the demo's window, once it shows the demo: a window
/// that has just opened, moved or come out from under another is drawn a
/// moment later.
fn drawn(platform: &mut LinuxPlatform, window: &Window) -> Captured {
    let mut refused = None;
    let drawn = wait_for(|| {
        let taken = take(platform, window);
        let taken = taken.map_err(|error| refused = Some(error));
        taken.ok().filter(is_the_demo)
    });
    drawn.unwrap_or_else(|| panic!("the window is captured and shows the demo: {refused:?}"))
}

/// Holds the server to have taken a request of the test's own.
pub(crate) fn done<C: RequestConnection>(sent: Result<VoidCookie<'_, C>, ConnectionError>) {
    let taken = sent.expect("a request").check();
    taken.expect("the server takes the request");
}

/// A window of the test's own in front of every other, in `MAGENTA`, at
/// `place`. No window manager is asked: it is where the test puts it.
pub(crate) fn in_front(own: &Desktop, place: Bounds) -> Id {
    let conn = own.conn();
    let window = conn.generate_id().expect("an id");
    let look = CreateWindowAux::new()
        .background_pixel(0x00ff_00ff)
        .override_redirect(1);
    let (x, y) = (place.x as i16, place.y as i16);
    let (width, height) = (place.width as u16, place.height as u16);
    let class = WindowClass::INPUT_OUTPUT;
    // Depth and visual 0: those of the root window.
    done(conn.create_window(0, window, own.root, x, y, width, height, 0, class, 0, &look));
    done(conn.map_window(window));
    window
}

/// A rectangle of 200x150 over the top left of `window`, 20 pixels in.
fn over(window: &Window) -> Bounds {
    Bounds {
        x: window.bounds.x + 20,
        y: window.bounds.y + 20,
        width: 200,
        height: 150,
    }
}

/// Asks the window manager, as a pager or a task bar does.
fn ask(own: &Desktop, window: Id, what: &str, data: [u32; 5]) {
    let conn = own.conn();
    let kind = conn.intern_atom(false, what.as_bytes());
    let kind = kind.expect("a request").reply().expect("the name").atom;
    let event = ClientMessageEvent::new(32, window, kind, data);
    let mask = EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY;
    done(conn.send_event(false, own.root, mask, event));
}

/// Moves `window` so that it hangs over the right and the bottom edge of
/// `screen`, and returns it as it is listed there.
fn off_the_edge(
    platform: &mut LinuxPlatform,
    own: &Desktop,
    window: &Window,
    screen: Bounds,
) -> Window {
    let (x, y) = (screen.width as i32 - 180, screen.height as i32 - 100);
    let to = ConfigureWindowAux::new().x(x).y(y);
    done(own.conn().configure_window(window.handle.0 as u32, &to));
    // The window manager puts its frame there, and the window inside it.
    let near = |at: Bounds| (at.x - x).abs() < 100 && (at.y - y).abs() < 100;
    let moved = |listed: &Window| listed.handle == window.handle && near(listed.bounds);
    listed(platform, moved)
}

/// Holds a minimised window to have no picture.
fn minimised_has_no_picture(platform: &mut LinuxPlatform, own: &Desktop, window: &Window) {
    // ICCCM: the state 3 is iconic.
    let id = window.handle.0 as u32;
    ask(own, id, "WM_CHANGE_STATE", [3, 0, 0, 0, 0]);
    // The window manager takes the window off the screen a moment later.
    let unmapped = wait_for(|| {
        let asked = own.conn().get_window_attributes(id).ok()?;
        (asked.reply().ok()?.map_state == MapState::UNMAPPED).then_some(())
    });
    unmapped.expect("the window manager minimises the window");
    not_shown(take(platform, window), "minimised");
}

/// Holds `taken` to be the answer for a window that is not shown.
pub(crate) fn not_shown(taken: Result<Captured, Error>, how: &str) {
    let refused = taken.expect_err("a window that is not shown has no picture");
    assert_eq!(refused.code, ErrorCode::Unsupported, "{refused:?}");
    assert!(refused.message.contains("is not shown"), "{refused:?}");
    println!("RAN: {how}: {}", refused.message);
}

/// Keeps a connection to the X server open until the tests end. A server
/// its last client left starts over, and takes down a connection that is
/// being opened at that moment: the next test's. A test that starts a GTK
/// demo leaves the accessibility registry connected; one that starts none
/// leaves this.
pub(crate) fn stay_connected() {
    let kept = Desktop::open(PATIENCE).expect("a connection to keep");
    std::mem::forget(kept);
}

#[test]
#[ignore = "starts a window manager and a GTK demo on the X display, and moves the demo's window"]
fn a_window_on_the_screen_is_captured_as_itself_or_not_at_all() {
    let _turn = turn();
    let mut platform = platform();
    let _window_manager = window_manager(&mut platform);
    let own = Desktop::open(PATIENCE).expect("a connection of the test's own");
    let _demo = Demo::start();
    let window = listed(&mut platform, |window| window.title == TITLE);

    let picture = drawn(&mut platform, &window);
    assert_eq!(picture.bounds, window.bounds);
    let (width, height) = (window.bounds.width, window.bounds.height);
    assert_eq!((picture.width, picture.height), (width, height));
    assert_eq!(picture.rgb.len(), (width * height * 3) as usize);
    let counted = colours(&picture);
    // Its background and its text, at the least.
    assert!(counted.len() > 2, "{} colours", counted.len());
    println!(
        "RAN: the demo's window is captured at {},{} {width}x{height}: {} of its {} pixels \
         are the colour of its style sheet, in {} colours",
        picture.bounds.x,
        picture.bounds.y,
        counted[&GREEN],
        width * height,
        counted.len()
    );
    let mut fastest = Duration::MAX;
    for _ in 0..5 {
        let began = Instant::now();
        take(&mut platform, &window).expect("the window is captured again");
        fastest = fastest.min(began.elapsed());
    }
    println!("RAN: one picture of it took {fastest:?} at best of 5");

    // Another window over a part of it.
    let front = in_front(&own, over(&window));
    let refused = take(&mut platform, &window);
    let refused = refused.expect_err("a covered window has no picture");
    assert_eq!(refused.code, ErrorCode::Unsupported, "{refused:?}");
    let said = "another window is in front of the window";
    assert!(refused.message.contains(said), "{refused:?}");
    println!("RAN: covered: {}", refused.message);
    done(own.conn().destroy_window(front));
    drawn(&mut platform, &window);

    let screen = platform.displays().expect("the displays")[0].bounds;
    let moved = off_the_edge(&mut platform, &own, &window, screen);
    let part = drawn(&mut platform, &moved);
    let on_screen = overlap(moved.bounds, screen);
    let on_screen = on_screen.expect("a part of it is on the screen");
    assert_eq!(part.bounds, on_screen);
    assert_eq!(part.width, on_screen.width);
    assert_eq!(part.height, on_screen.height);
    assert!(part.width < width && part.height < height, "{on_screen:?}");
    println!(
        "RAN: partly off the screen at {},{}: the part on it is captured, {}x{}",
        moved.bounds.x, moved.bounds.y, part.width, part.height
    );

    minimised_has_no_picture(&mut platform, &own, &moved);
    // Shown again, it has one.
    done(own.conn().map_window(window.handle.0 as u32));
    drawn(&mut platform, &moved);
}

#[test]
#[ignore = "starts a window manager and a GTK demo on the X display, and redirects its windows"]
fn a_window_the_server_keeps_is_captured_whole_when_covered_and_off_the_screen() {
    let _turn = turn();
    let mut platform = platform();
    let _window_manager = window_manager(&mut platform);
    let own = Desktop::open(PATIENCE).expect("a connection of the test's own");
    // What a compositing manager asks of the server, but for the drawing:
    // the server keeps each window of the screen in a pixmap of its own,
    // and goes on putting them on the screen itself. It lasts as long as
    // the connection.
    let conn = own.conn();
    let redirected = conn.composite_redirect_subwindows(own.root, Redirect::AUTOMATIC);
    let redirected = redirected.ok().and_then(|asked| asked.check().ok());
    if redirected.is_none() {
        assert!(!required(), "this X server redirects no window");
        println!("NOT VERIFIED: a redirected window: this X server has no Composite extension");
        return;
    }
    let _demo = Demo::start();
    let window = listed(&mut platform, |window| window.title == TITLE);
    let (width, height) = (window.bounds.width, window.bounds.height);
    drawn(&mut platform, &window);

    let front = in_front(&own, over(&window));
    // The first picture with the other window in front, and no later one.
    let covered = take(&mut platform, &window);
    let covered = covered.expect("the server keeps the covered window");
    assert_eq!(covered.bounds, window.bounds);
    assert_eq!((covered.width, covered.height), (width, height));
    let counted = colours(&covered);
    assert!(is_the_demo(&covered), "{:?}", counted.get(&MAGENTA));
    println!(
        "RAN: redirected and covered: the window's own {width}x{height} pixels, {} of them its \
         colour and none the colour of the window in front",
        counted[&GREEN]
    );
    // The screen shows the window in front there, all that is on it.
    let screen = platform.displays().expect("the displays")[0].bounds;
    let seen = overlap(over(&window), screen).expect("it is on the screen");
    let display = platform.capture(CaptureTarget::Display(1));
    let display = colours(&display.expect("the display is captured"));
    let seen = (seen.width * seen.height) as usize;
    assert_eq!(display.get(&MAGENTA), Some(&seen));
    done(conn.destroy_window(front));

    let moved = off_the_edge(&mut platform, &own, &window, screen);
    let whole = drawn(&mut platform, &moved);
    assert_eq!(whole.bounds, moved.bounds);
    assert_eq!((whole.width, whole.height), (width, height));
    assert_ne!(overlap(moved.bounds, screen), Some(moved.bounds));
    println!(
        "RAN: redirected and partly off the screen at {},{}: captured whole, {width}x{height}",
        moved.bounds.x, moved.bounds.y
    );

    minimised_has_no_picture(&mut platform, &own, &moved);
}
