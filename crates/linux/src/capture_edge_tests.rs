//! Pictures of windows and of a display at the edges of what the capture
//! handles, on a real X server: a size over the bound, windows in front
//! that hide nothing, a window inside one that is not shown, the name of
//! the server's pixmap, a display away from the corner of the screen and
//! borders. Ignored by default; `platform_tests` says how to run them.
//! They need the X server alone. The windows are the test's own, made over
//! a connection of its own, and go with it.

use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::Bounds;
use offhand_core::platform::Captured;
use x11rb::connection::Connection;
use x11rb::protocol::composite::{ConnectionExt as _, Redirect};
use x11rb::protocol::randr::{ConnectionExt as _, MonitorInfo};
use x11rb::protocol::xproto::{
    Atom, ConnectionExt as _, CreateWindowAux, Window as Id, WindowClass,
};

use crate::capture;
use crate::capture_own_tests::made;
use crate::capture_race_tests::at;
use crate::capture_tests::{GREEN, MAGENTA, colours, done, in_front, not_shown, stay_connected};
use crate::display_list;
use crate::platform_tests::{PATIENCE, required, turn};
use crate::x11::Desktop;

/// The connection that takes the pictures and one of the test's own.
fn connections() -> (Desktop, Desktop) {
    stay_connected();
    let desktop = Desktop::open(PATIENCE).expect("the connection that takes the pictures");
    let own = Desktop::open(PATIENCE).expect("a connection of the test's own");
    (desktop, own)
}

/// Holds `taken` to be a picture of `bounds` in the window's own colour
/// alone.
fn solid(taken: Result<Captured, Error>, bounds: Bounds, what: &str) {
    let picture = taken.unwrap_or_else(|error| panic!("{what}: {error:?}"));
    assert_eq!(picture.bounds, bounds, "{what}");
    let all = (bounds.width * bounds.height) as usize;
    let counted = colours(&picture);
    assert_eq!(counted.get(&GREEN), Some(&all), "{what}: {counted:?}");
    println!(
        "RAN: {what}: {}x{}, every pixel the window's own",
        bounds.width, bounds.height
    );
}

/// Has the server keep `window` in a pixmap of its own, as a compositing
/// manager has it do. False where it has no Composite extension, which
/// fails the test where a display is required.
fn redirect(own: &Desktop, window: Id) -> bool {
    let asked = own
        .conn()
        .composite_redirect_window(window, Redirect::AUTOMATIC);
    let redirected = asked.ok().and_then(|asked| asked.check().ok()).is_some();
    if !redirected {
        assert!(!required(), "this X server redirects no window");
        println!("NOT VERIFIED: a redirected window: this X server has no Composite extension");
    }
    redirected
}

#[test]
#[ignore = "shows a window of its own of 8200x8200 on the X display"]
fn a_picture_larger_than_the_bound_is_refused_before_it_is_asked_for() {
    let _turn = turn();
    let (desktop, own) = connections();
    // 67,240,000 pixels, over the 64 x 1024 x 1024 a picture may have; the
    // server keeps all of it, off the screen too.
    let window = made(&own, own.root, at(0, 0, 8200, 8200), 0, false).expect("a window");
    if !redirect(&own, window) {
        return;
    }
    done(own.conn().map_window(window));
    let refused = capture::window(&desktop, window).expect_err("the picture is too large");
    assert_eq!(refused.code, ErrorCode::Unsupported, "{refused:?}");
    let said = "a picture of 8200x8200 pixels is larger than offhand takes";
    assert!(refused.message.contains(said), "{refused:?}");
    println!("RAN: a window of 8200x8200: {}", refused.message);
}

#[test]
#[ignore = "shows windows of its own on the X display"]
fn an_unmapped_or_input_only_window_in_front_is_no_cover() {
    let _turn = turn();
    let (desktop, own) = connections();
    let conn = own.conn();
    let home = at(200, 150, 300, 200);
    let window = made(&own, own.root, home, 0, false).expect("a window");
    done(conn.map_window(window));
    // Made after the window, so in front of it, and never mapped.
    let unmapped = made(&own, own.root, at(250, 180, 200, 150), 0, false).expect("a window");
    solid(
        capture::window(&desktop, window),
        home,
        "an unmapped window in front",
    );
    done(conn.destroy_window(unmapped));
    // Mapped, in front, and drawing nothing.
    let input = conn.generate_id().expect("an id");
    let look = CreateWindowAux::new().override_redirect(1);
    let class = WindowClass::INPUT_ONLY;
    done(conn.create_window(0, input, own.root, 250, 180, 200, 150, 0, class, 0, &look));
    done(conn.map_window(input));
    solid(
        capture::window(&desktop, window),
        home,
        "an input-only window in front",
    );
    // A window that draws, at the same place, covers it.
    let cover = in_front(&own, at(250, 180, 200, 150));
    let refused = capture::window(&desktop, window).expect_err("a covered window");
    assert!(
        refused.message.contains("another window is in front"),
        "{refused:?}"
    );
    done(conn.destroy_window(cover));
}

#[test]
#[ignore = "shows windows of its own on the X display"]
fn a_window_mapped_inside_an_unmapped_parent_is_not_shown() {
    let _turn = turn();
    let (desktop, own) = connections();
    let parent = made(&own, own.root, at(200, 150, 300, 200), 0, false).expect("a window");
    let child = made(&own, parent, at(10, 10, 100, 80), 0, false).expect("a window");
    done(own.conn().map_window(child));
    not_shown(
        capture::window(&desktop, child),
        "mapped inside an unmapped window",
    );
    done(own.conn().map_window(parent));
    solid(
        capture::window(&desktop, child),
        at(210, 160, 100, 80),
        "its parent mapped",
    );
}

/// Whether `id` names a window or a pixmap of the server now.
fn names_a_drawable(own: &Desktop, id: u32) -> bool {
    let asked = own.conn().get_geometry(id).expect("a request");
    asked.reply().is_ok()
}

#[test]
#[ignore = "shows a window of its own on the X display and redirects it"]
fn the_name_of_the_servers_pixmap_is_given_back_after_each_capture() {
    let _turn = turn();
    let (desktop, own) = connections();
    let home = at(200, 150, 300, 200);
    let window = made(&own, own.root, home, 0, false).expect("a window");
    if !redirect(&own, window) {
        return;
    }
    done(own.conn().map_window(window));
    // The ids the capture gives out lie between these two, one step of the
    // mask apart.
    let conn = desktop.conn();
    let mask = conn.setup().resource_id_mask;
    let step = 1u32 << mask.trailing_zeros();
    let first = conn.generate_id().expect("an id");
    for _ in 0..3 {
        solid(capture::window(&desktop, window), home, "redirected");
    }
    let last = conn.generate_id().expect("an id");
    let given = (first + step..last).step_by(step as usize);
    assert!(given.len() >= 3, "{} ids were given out", given.len());
    let kept: Vec<u32> = given.filter(|&id| names_a_drawable(&own, id)).collect();
    assert!(kept.is_empty(), "these names still name a pixmap: {kept:?}");
    println!("RAN: three captures named the window's pixmap, and every name was given back");
}

/// A display of the test's own, on the RandR list of monitors until this
/// is dropped.
struct Monitor<'a>(&'a Desktop, Atom);

impl Drop for Monitor<'_> {
    fn drop(&mut self) {
        // Waits for the server's answer: a request only flushed was still
        // undone when the connection closed, and the display stayed listed
        // for every later test of the run.
        let deleted = self.0.conn().randr_delete_monitor(self.0.root, self.1);
        _ = deleted.map(|asked| asked.check());
    }
}

#[test]
#[ignore = "adds a display to the X server's list and shows a window of its own on it"]
fn a_display_away_from_the_corner_of_the_screen_is_its_own_rectangle() {
    let _turn = turn();
    let (desktop, own) = connections();
    let conn = own.conn();
    let name = conn.intern_atom(false, b"OFFHAND-TEST").expect("a request");
    let name = name.reply().expect("the name").atom;
    let place = at(100, 50, 400, 300);
    let monitor = MonitorInfo {
        name,
        primary: false,
        automatic: false,
        x: 100,
        y: 50,
        width: 400,
        height: 300,
        width_in_millimeters: 100,
        height_in_millimeters: 75,
        outputs: Vec::new(),
    };
    let added = conn.randr_set_monitor(own.root, monitor);
    if added.ok().and_then(|asked| asked.check().ok()).is_none() {
        assert!(
            !required(),
            "this X server takes no display of a test's own"
        );
        println!("NOT VERIFIED: a display away from the corner: this X server takes none");
        return;
    }
    let _monitor = Monitor(&own, name);
    let displays = display_list::list(&desktop).expect("the displays");
    let display = displays.iter().find(|display| display.bounds == place);
    let display = display.unwrap_or_else(|| panic!("the display is listed: {displays:?}"));
    // 30,40 inside the display.
    let _mark = in_front(&own, at(130, 90, 50, 60));
    let picture = capture::display(&desktop, display.number).expect("the display");
    assert_eq!(picture.bounds, place);
    assert_eq!((picture.width, picture.height), (400, 300));
    let pixel = |x: u32, y: u32| {
        let at = ((y * picture.width + x) * 3) as usize;
        [picture.rgb[at], picture.rgb[at + 1], picture.rgb[at + 2]]
    };
    assert_eq!((pixel(30, 40), pixel(79, 99)), (MAGENTA, MAGENTA));
    assert!(pixel(29, 40) != MAGENTA && pixel(30, 39) != MAGENTA);
    assert!(pixel(80, 99) != MAGENTA && pixel(79, 100) != MAGENTA);
    assert_eq!(colours(&picture).get(&MAGENTA), Some(&(50 * 60)));
    println!(
        "RAN: display {} at 100,50 400x300 is captured there, with the test's window at 30,40",
        display.number
    );
}

#[test]
#[ignore = "shows windows of its own with borders on the X display and redirects one"]
fn a_border_is_no_part_of_the_picture_and_covers_what_it_lies_over() {
    let _turn = turn();
    let (desktop, own) = connections();
    let conn = own.conn();
    // Its corner, outside the border, at 200,150; what it draws in starts
    // 7 pixels further in.
    let window = made(&own, own.root, at(200, 150, 300, 200), 7, false).expect("a window");
    done(conn.map_window(window));
    let inner = at(207, 157, 300, 200);
    solid(
        capture::window(&desktop, window),
        inner,
        "a border of 7 on the screen",
    );
    // A window whose border alone, 10 wide, reaches 5 pixels into it: its
    // corner at 502, what it draws in from 512, and the window's right
    // edge at 507.
    let cover = made(&own, own.root, at(502, 207, 100, 50), 10, false).expect("a window");
    done(conn.map_window(cover));
    let refused = capture::window(&desktop, window).expect_err("the border covers it");
    assert!(
        refused.message.contains("another window is in front"),
        "{refused:?}"
    );
    println!("RAN: a window in front whose border alone lies over it covers it");
    done(conn.destroy_window(cover));
    if !redirect(&own, window) {
        return;
    }
    solid(
        capture::window(&desktop, window),
        inner,
        "a border of 7, redirected",
    );
}
