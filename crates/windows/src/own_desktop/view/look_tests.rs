//! How the watch window is put in its place: never by a call that could
//! activate it. And what a look makes of a window that is minimised and of
//! one that is maximised (issue 261), which is a measurement and ignored by
//! default; run it by hand with
//! `cargo test -p offhand-windows --lib view::look_tests -- --ignored --nocapture`.
//! It opens System Information, by its English name, on a desktop of its
//! own, and makes the watch window there as well, so nothing shows on the
//! person's desktop, and the app ends with the test.

use std::ffi::c_void;
use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::actions::WindowChange;
use offhand_core::config::Watch;
use offhand_core::platform::{OpenTarget, Platform, WindowState};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowRect, HWND_TOP, HWND_TOPMOST, IsIconic, SWP_NOACTIVATE, SWP_NOZORDER, SWP_SHOWWINDOW,
};

use super::Window;
use super::look::{Look, placing};
use super::place::frame;
use super::spot::Spot;
use crate::WindowsPlatform;
use crate::{capture, window_list};

#[test]
fn every_way_the_watch_window_is_put_in_its_place_shows_it_and_never_activates_it() {
    for (first, on_top) in [(true, true), (true, false), (false, true), (false, false)] {
        let (above, flags) = placing(first, on_top);
        // Without this flag the call makes the window the active one,
        // which takes the person's keyboard.
        assert!(flags.contains(SWP_NOACTIVATE), "{first}, {on_top}");
        // And every look shows it, so one that was hidden is back.
        assert!(flags.contains(SWP_SHOWWINDOW), "{first}, {on_top}");
        // Only the first look says where it stands among their windows.
        assert_eq!(flags.contains(SWP_NOZORDER), !first, "{on_top}");
        let stands = match (first, on_top) {
            (true, true) => Some(HWND_TOPMOST),
            (true, false) => Some(HWND_TOP),
            (false, true | false) => None,
        };
        assert_eq!(above, stands, "{first}, {on_top}");
    }
}

/// The rectangle Windows gives for `window`: left, top, right, bottom.
fn rectangle(window: HWND) -> [i32; 4] {
    let mut own = RECT::default();
    // SAFETY: the pointer is to `own`, which the call fills.
    unsafe { GetWindowRect(window, &raw mut own) }.expect("the window is there");
    [own.left, own.top, own.right, own.bottom]
}

#[test]
#[ignore = "opens System Information, by its English name, on a desktop of its own"]
fn what_a_look_makes_of_a_window_that_is_minimised_and_of_one_that_is_maximised() {
    let mut platform = WindowsPlatform::on_own_desktop(Duration::from_secs(5))
        .expect("Windows makes a desktop and UI Automation starts");
    let app = OpenTarget::App("System Information".to_owned());
    platform.open(&app, 10).expect("the app starts");
    let deadline = Instant::now() + Duration::from_secs(20);
    let app = loop {
        let listed = platform.windows();
        let listed = listed.expect("the desktop's windows are listed");
        if let Some(window) = listed.first() {
            break window.handle;
        }
        assert!(Instant::now() < deadline, "the app shows its window");
        sleep(Duration::from_millis(250));
    };
    let own = platform.own.as_ref().expect("the platform has its desktop");
    let handles = (own.desktop.0 as usize, own.job.0 as usize);
    // This thread is on that desktop until the platform is dropped, so the
    // watch window it makes is there too, hidden until the first look. It
    // goes before the platform does: declared after it, dropped first.
    let watch = Window::make(false).expect("the watch window is made");
    let there = window_list::top_level(platform.listed_desktop());
    let there = there.expect("the desktop's windows are listed");
    assert!(there.contains(&watch.0), "the watch window is not there");
    let mut look = Look::new(watch.0, handles, Watch::default());
    let mut spot = Spot::default();
    let screen = capture::displays().ok().as_deref().and_then(frame);
    println!("the screen: {screen:?}");

    let hwnd = HWND(app.0 as *mut c_void);
    let mut seen = Vec::new();
    let states = [
        (None, WindowState::Normal),
        (Some(WindowChange::Minimize), WindowState::Minimized),
        (Some(WindowChange::Maximize), WindowState::Maximized),
    ];
    for (change, state) in states {
        let placed = platform.window(app, change);
        let placed = placed.expect("the window is placed");
        assert_eq!(placed.state, state, "{change:?}");
        // SAFETY: the call takes the handle by value and only looks.
        let iconic = unsafe { IsIconic(hwnd) }.as_bool();
        let drawn = crate::frame::drawn(hwnd).map(|d| [d.left, d.top, d.right, d.bottom]);
        let said = look.again(&mut spot);
        let said = said.expect("the watch window is put in its place");
        let (lines, caption) = said.expect("the look found something new");
        let [left, top, right, bottom] = rectangle(watch.0);
        let picture = (right - left, bottom - top - caption as i32);
        println!(
            "{state:?}: Windows says minimised: {iconic}, its rectangle {:?}, drawn in \
             {drawn:?}; the watch window says {:?} over a picture of {} by {}",
            rectangle(hwnd),
            lines[0],
            picture.0,
            picture.1
        );
        // A minimised window is left out, and any other is drawn.
        assert_eq!(picture.1 == 0, state == WindowState::Minimized, "{state:?}");
        seen.push(format!("{state:?} {} by {}", picture.0, picture.1));
    }
    println!(
        "RAN: the watch window's picture of one window: {}",
        seen.join(", ")
    );
}
