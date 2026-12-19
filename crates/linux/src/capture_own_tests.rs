//! Pictures of windows the test makes itself, and of the display, on a
//! real X server. Ignored by default; `platform_tests` says how to run
//! them and what they need. The windows are made over a connection of the
//! test's own and go with it.

use std::process;
use std::time::{Duration, Instant};

use offhand_core::error::ErrorCode;
use offhand_core::perception::Bounds;
use offhand_core::platform::{CaptureTarget, Captured, Platform, WindowHandle};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    AtomEnum, ColormapAlloc, ConnectionExt as _, CreateWindowAux, PropMode, Visualid, Window as Id,
    WindowClass,
};
use x11rb::wrapper::ConnectionExt as _;

use crate::LinuxPlatform;
use crate::capture_tests::{
    GREEN, MAGENTA, colours, done, in_front, listed, not_shown, stay_connected, take,
};
use crate::platform_tests::{PATIENCE, platform, required, turn, wait_for, window_manager};
use crate::x11::Desktop;

/// The first visual of 32 bits of the screen. None where the server has
/// none.
fn visual32(own: &Desktop) -> Option<Visualid> {
    let mut screens = own.conn().setup().roots.iter();
    let screen = screens.find(|screen| screen.root == own.root);
    let screen = screen.expect("the screen of the root window");
    let mut depths = screen.allowed_depths.iter();
    let deep = depths.find(|depth| depth.depth == 32)?;
    Some(deep.visuals.first()?.visual_id)
}

/// A window of the test's own inside `parent`, `GREEN` within a border of
/// `MAGENTA`, that no window manager is asked about and that is not yet
/// shown. With `deep` it is one of 32 bits with an alpha of 0, and None
/// where the server has no such visual.
pub(crate) fn made(
    own: &Desktop,
    parent: Id,
    place: Bounds,
    border: u16,
    deep: bool,
) -> Option<Id> {
    let conn = own.conn();
    let window = conn.generate_id().expect("an id");
    let mut look = CreateWindowAux::new()
        .background_pixel(0x0012_c456)
        .border_pixel(0x00ff_00ff)
        .override_redirect(1);
    // Depth and visual 0: those of the parent.
    let (mut depth, mut visual) = (0, 0);
    if deep {
        (depth, visual) = (32, visual32(own)?);
        let colours = conn.generate_id().expect("an id");
        done(conn.create_colormap(ColormapAlloc::NONE, colours, own.root, visual));
        look = look.colormap(colours);
    }
    let (x, y) = (place.x as i16, place.y as i16);
    let (width, height) = (place.width as u16, place.height as u16);
    let class = WindowClass::INPUT_OUTPUT;
    done(conn.create_window(
        depth, window, parent, x, y, width, height, border, class, visual, &look,
    ));
    Some(window)
}

/// A window of the test's own in 32 bits, 301x200, every pixel `GREEN`
/// and fully see-through, for the window manager to manage. None where
/// the server has no visual of 32 bits.
fn deep(own: &Desktop) -> Option<Id> {
    let conn = own.conn();
    let visual = visual32(own)?;
    let (colours, window) = (conn.generate_id().ok()?, conn.generate_id().ok()?);
    done(conn.create_colormap(ColormapAlloc::NONE, colours, own.root, visual));
    // A window of another depth than its parent names its own border and
    // colours. The pixel is `GREEN` under an alpha of 0.
    let look = CreateWindowAux::new()
        .background_pixel(0x0012_c456)
        .border_pixel(0)
        .colormap(colours);
    let (class, root) = (WindowClass::INPUT_OUTPUT, own.root);
    done(conn.create_window(
        32, window, root, 100, 100, 301, 200, 0, class, visual, &look,
    ));
    // The listing takes a window by the process it names.
    let (pid, number) = (own.atoms._NET_WM_PID, AtomEnum::CARDINAL);
    let process = [process::id()];
    done(conn.change_property32(PropMode::REPLACE, window, pid, number, &process));
    done(conn.map_window(window));
    Some(window)
}

#[test]
#[ignore = "starts a window manager on the X display and shows two windows of its own"]
fn a_window_in_32_bits_is_captured_solid_and_an_unmapped_one_not_at_all() {
    let _turn = turn();
    stay_connected();
    let mut platform = platform();
    let own = Desktop::open(PATIENCE).expect("a connection of the test's own");
    let Some(id) = deep(&own) else {
        assert!(!required(), "this X server has no visual of 32 bits");
        println!("NOT VERIFIED: a window in 32 bits: this X server has no such visual");
        return;
    };
    // The window is there before the window manager starts, which takes
    // on the windows it finds: one shown while it starts was seen to stay
    // unmanaged, once in sixty runs.
    let _window_manager = window_manager(&mut platform);
    let handle = WindowHandle(id.into());
    let window = listed(&mut platform, |window| window.handle == handle);
    assert_eq!((window.bounds.width, window.bounds.height), (301, 200));
    let all = 301 * 200;
    let solid = |picture: &Captured| colours(picture).get(&GREEN) == Some(&all);
    let picture = wait_for(|| take(&mut platform, &window).ok().filter(solid));
    let picture = picture.expect("every pixel of the window has its colour");
    assert_eq!(picture.bounds, window.bounds);
    assert_eq!(picture.rgb.len(), all * 3);

    // The server keeps a window of another depth than the screen by
    // itself, so it is captured as itself with another in front.
    let over = Bounds {
        width: 200,
        height: 150,
        ..window.bounds
    };
    let front = in_front(&own, over);
    let covered = take(&mut platform, &window);
    let covered = covered.expect("the server keeps the covered window");
    assert!(solid(&covered), "{:?}", colours(&covered));
    println!(
        "RAN: a window in 32 bits with an alpha of 0 is captured in its colour, all {all} \
         pixels, also with another window in front"
    );
    done(own.conn().destroy_window(front));

    // Unmapped by its own program, and not listed anew.
    done(own.conn().unmap_window(id));
    not_shown(take(&mut platform, &window), "unmapped");
}

#[test]
#[ignore = "shows a window of its own on the X display and takes a picture of the display"]
fn a_display_is_captured_at_its_size_with_what_is_on_it() {
    let _turn = turn();
    stay_connected();
    let mut platform = platform();
    let own = Desktop::open(PATIENCE).expect("a connection of the test's own");
    let displays = platform.displays().expect("the displays");
    let first = displays[0].bounds;
    let mark = Bounds {
        x: first.x + 30,
        y: first.y + 40,
        width: 50,
        height: 60,
    };
    let _front = in_front(&own, mark);
    let shoot = |platform: &mut LinuxPlatform| platform.capture(CaptureTarget::Display(1));
    let marked = |picture: &Captured| colours(picture).get(&MAGENTA) == Some(&(50 * 60));
    let picture = wait_for(|| shoot(&mut platform).ok().filter(marked));
    let picture = picture.expect("the display is captured with the test's window on it");
    assert_eq!(picture.bounds, first);
    assert_eq!((picture.width, picture.height), (first.width, first.height));
    let pixel = |x: u32, y: u32| {
        let at = ((y * picture.width + x) * 3) as usize;
        [picture.rgb[at], picture.rgb[at + 1], picture.rgb[at + 2]]
    };
    // The corners of the test's window, and the pixels beside them.
    assert_eq!((pixel(30, 40), pixel(79, 99)), (MAGENTA, MAGENTA));
    assert!(pixel(29, 40) != MAGENTA && pixel(30, 39) != MAGENTA);
    assert!(pixel(80, 99) != MAGENTA && pixel(79, 100) != MAGENTA);
    println!(
        "RAN: display 1 is captured at {},{} {}x{}, with the test's window where it is",
        first.x, first.y, picture.width, picture.height
    );
    let mut fastest = Duration::MAX;
    for _ in 0..5 {
        let began = Instant::now();
        shoot(&mut platform).expect("the display is captured again");
        fastest = fastest.min(began.elapsed());
    }
    println!("RAN: one picture of it took {fastest:?} at best of 5");

    for number in [0, displays.len() as u32 + 1, u32::MAX] {
        let refused = platform.capture(CaptureTarget::Display(number));
        let refused = refused.expect_err("no display has that number");
        assert_eq!(refused.code, ErrorCode::StaleRef, "{number}");
        let said = format!(
            "no display has the number {number}; this computer has {}",
            displays.len()
        );
        assert_eq!(refused.message, said);
    }
    println!("RAN: a number no display has is stale_ref");
}
