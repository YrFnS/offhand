//! `window` lines under a stand-in for a window manager (`stand_in_tests`),
//! on a real X server that has none. Ignored by default; `platform_tests`
//! says how to run them.

use offhand_core::actions::WindowChange;
use offhand_core::platform::{Platform, WindowHandle, WindowState};
use x11rb::protocol::xproto::{AtomEnum, PropMode};
use x11rb::wrapper::ConnectionExt as _;

use crate::LinuxPlatform;
use crate::capture_tests::{done, listed, stay_connected};
use crate::platform_tests::{PATIENCE, turn};
use crate::stand_in_tests::{StandInManager, Start, Ways};
use crate::window_control_tests::{MOVE, RESIZE, change, made, unmanaged};
use crate::x11::Desktop;

/// Runs `test` on a window that starts as `start` under a stand-in with
/// these `ways`. False where the display has a window manager.
fn managed(ways: Ways, start: Start, test: impl FnOnce(&mut LinuxPlatform, WindowHandle)) -> bool {
    let Some(mut platform) = unmanaged() else {
        return false;
    };
    let own = Desktop::open(PATIENCE).expect("a connection of the test's own");
    let id = made(&own, 0);
    if ways.gravity > 0 {
        let mut hints = [0; 18];
        (hints[0], hints[17]) = (1 << 9, ways.gravity);
        let (property, kind) = (AtomEnum::WM_NORMAL_HINTS, AtomEnum::WM_SIZE_HINTS);
        let conn = own.conn();
        done(conn.change_property32(PropMode::REPLACE, id, property, kind, &hints));
    }
    let _manager = StandInManager::start(id, ways, start);
    let window = WindowHandle(id.into());
    listed(&mut platform, |listed| listed.handle == window);
    test(&mut platform, window);
    true
}

#[test]
#[ignore = "takes the place of the window manager on an X display that has none"]
fn a_window_of_each_gravity_ends_where_it_was_asked_to() {
    let _turn = turn();
    stay_connected();
    let by_the_book = (0..=10).map(|gravity| Ways {
        gravity,
        ..Ways::default()
    });
    let off_middle = [2, 4, 5, 6, 8].map(|gravity| Ways {
        gravity,
        off_middle: true,
        ..Ways::default()
    });
    let silent = [1, 9].map(|gravity| Ways {
        gravity,
        silent: true,
        ..Ways::default()
    });
    for ways in by_the_book.chain(off_middle).chain(silent) {
        let ran = managed(ways, Start::Shown, |platform, window| {
            let moved = change(platform, window, MOVE);
            change(platform, window, WindowChange::Maximize);
            let back = change(platform, window, WindowChange::Restore);
            assert_eq!(back, moved, "{ways:?}");
            // The same place again, and then a size: the corner stays.
            change(platform, window, MOVE);
            let sized = change(platform, window, RESIZE);
            assert_eq!((sized.bounds.x, sized.bounds.y), (150, 120), "{ways:?}");
        });
        if !ran {
            return;
        }
    }
    println!("RAN: 18 windows moved, maximized, restored, moved again and resized in place");
}

#[test]
#[ignore = "takes the place of the window manager on an X display that has none"]
fn a_window_on_another_workspace_or_rolled_up_is_not_minimized_and_can_be() {
    let _turn = turn();
    stay_connected();
    let hides_rolled = Ways {
        hides_rolled: true,
        ..Ways::default()
    };
    for (ways, start) in [
        (Ways::default(), Start::Elsewhere),
        (Ways::default(), Start::RolledUp),
        (hides_rolled, Start::RolledUp),
    ] {
        let ran = managed(ways, start, |platform, window| {
            let what = format!("{ways:?} {start:?}");
            let was = platform.window(window, None).expect("the window is read");
            assert_eq!(was.state, WindowState::Normal, "{what}");
            change(platform, window, MOVE);
            change(platform, window, RESIZE);
            let folded = change(platform, window, WindowChange::Minimize);
            assert_eq!(folded.state, WindowState::Minimized, "{what}");
        });
        if !ran {
            return;
        }
    }
    println!("RAN: a window on another workspace and one rolled up were moved and minimized");
}

#[test]
#[ignore = "takes the place of the window manager on an X display that has none"]
fn a_restore_unrolls_a_window_that_is_rolled_up() {
    let _turn = turn();
    stay_connected();
    managed(Ways::default(), Start::RolledUp, |platform, window| {
        let picture = |platform: &mut LinuxPlatform| {
            let window = offhand_core::platform::CaptureTarget::Window(window);
            platform.capture(window).is_ok()
        };
        assert!(!picture(platform), "nothing of it shows");
        change(platform, window, WindowChange::Restore);
        assert!(picture(platform), "it shows again");
        println!("RAN: `window restore` unrolled a rolled-up window");
    });
}
