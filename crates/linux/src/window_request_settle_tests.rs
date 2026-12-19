//! When a read of a window that was asked to change is the answer
//! (`window_request::settled`): no test here asks a server.

use offhand_core::actions::WindowChange;
use offhand_core::perception::Bounds;
use offhand_core::platform::{Placed, WindowState};

use crate::window_request::{STEADY, settled, steady};
use crate::window_request_tests::{ALL, window};

const FULL: Bounds = Bounds {
    x: 0,
    y: 19,
    width: 1280,
    height: 1005,
};

/// A window that reads as `to` asks, and the window it was before.
fn changed(to: WindowChange) -> (Placed, Placed) {
    let was = window(WindowState::Normal, false);
    let mut now = was;
    match to {
        WindowChange::Front => now.front = true,
        WindowChange::Move { x, y } => (now.bounds.x, now.bounds.y) = (x, y),
        WindowChange::Resize { width, height } => {
            (now.bounds.width, now.bounds.height) = (width, height);
        }
        WindowChange::Minimize => now.state = WindowState::Minimized,
        WindowChange::Maximize => (now.state, now.bounds) = (WindowState::Maximized, FULL),
        WindowChange::Restore => {
            let was = Placed {
                state: WindowState::Maximized,
                bounds: FULL,
                front: false,
            };
            return (was, now);
        }
    }
    (was, now)
}

#[test]
fn a_maximize_is_read_back_only_once_the_size_has_moved_too() {
    let was = window(WindowState::Normal, false);
    // The atoms are set and the frame is still at its old size.
    let atoms_first = window(WindowState::Maximized, false);
    assert!(!settled(WindowChange::Maximize, &was, &atoms_first, STEADY));
    let mut full = atoms_first;
    full.bounds = FULL;
    assert!(settled(WindowChange::Maximize, &was, &full, STEADY));
    // Back from maximized: the state alone is not enough either.
    let restored_at_full_size = window(WindowState::Normal, false);
    let mut maximized = full;
    maximized.state = WindowState::Maximized;
    let mut still_full = restored_at_full_size;
    still_full.bounds = full.bounds;
    let restore = WindowChange::Restore;
    assert!(!settled(restore, &maximized, &still_full, STEADY));
    assert!(settled(restore, &maximized, &restored_at_full_size, STEADY));
    // A change that keeps the size is read back by its state alone.
    let folded = window(WindowState::Minimized, false);
    assert!(settled(WindowChange::Minimize, &was, &folded, STEADY));
}

#[test]
fn no_change_is_read_back_before_the_window_has_read_the_same_often_enough() {
    // More than two: a window manager that moves a window in steps of 16 ms
    // gives two reads 5 ms apart the same in the middle of the way.
    const { assert!(STEADY > 2) };
    for to in ALL {
        let (was, now) = changed(to);
        assert!(now.shows(to), "{to}");
        for same in 1..STEADY {
            assert!(!settled(to, &was, &now, same), "{to} after {same} reads");
        }
        assert!(settled(to, &was, &now, STEADY), "{to}");
        assert!(settled(to, &was, &now, STEADY + 1), "{to}");
        // However often it reads the same, a window that does not show
        // the change is not the answer.
        assert!(!settled(to, &was, &was, STEADY), "{to}");
    }
    // The front of a minimized window, which brings it back.
    let folded = window(WindowState::Minimized, false);
    let back = window(WindowState::Normal, true);
    assert!(!settled(WindowChange::Front, &folded, &back, STEADY - 1));
    assert!(settled(WindowChange::Front, &folded, &back, STEADY));
}

#[test]
fn a_read_that_differs_in_state_rectangle_or_front_alone_starts_the_count_again() {
    let was = window(WindowState::Normal, false);
    // The first read, and each one that reads as the one before it.
    assert_eq!(steady(None, &was, 0), 1);
    assert_eq!(steady(Some(&was), &was, 1), 2);
    assert_eq!(steady(Some(&was), &was, STEADY - 1), STEADY);
    // A window manager gives a window it brought back the front after it
    // has stopped moving: the front alone is a change.
    let mut fronted = was;
    fronted.front = true;
    assert_eq!(steady(Some(&was), &fronted, STEADY - 1), 1);
    let mut moved = was;
    moved.bounds.x += 1;
    assert_eq!(steady(Some(&was), &moved, STEADY - 1), 1);
    let mut sized = was;
    sized.bounds.height += 1;
    assert_eq!(steady(Some(&was), &sized, STEADY - 1), 1);
    let folded = window(WindowState::Minimized, false);
    assert_eq!(steady(Some(&was), &folded, STEADY - 1), 1);
}
