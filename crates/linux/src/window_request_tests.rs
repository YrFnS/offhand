//! What the window manager is asked for each change of a window, as it is
//! laid out, and how its answers are read: no test here asks a server. The
//! numbers are the ones of the EWMH and ICCCM texts.

use offhand_core::actions::WindowChange;
use offhand_core::error::ErrorCode;
use offhand_core::perception::Bounds;
use offhand_core::platform::{Placed, WindowState};

use crate::window_request::{
    Atoms, Manager, Request, Sent, elsewhere, manager, request, sent, settled, state,
};

/// Atoms as a server might number them: each another number.
const ATOMS: Atoms = Atoms {
    _NET_SUPPORTING_WM_CHECK: 301,
    _NET_SUPPORTED: 302,
    _NET_MOVERESIZE_WINDOW: 303,
    _NET_WM_STATE: 304,
    _NET_WM_STATE_MAXIMIZED_VERT: 305,
    _NET_WM_STATE_MAXIMIZED_HORZ: 306,
    _NET_ACTIVE_WINDOW: 307,
    _NET_WM_DESKTOP: 308,
    _NET_CURRENT_DESKTOP: 309,
    WM_STATE: 310,
    WM_CHANGE_STATE: 311,
};

/// A window manager that takes every request.
const FULL: Manager = Manager {
    runs: true,
    move_resize: true,
    maximize: true,
    front: true,
};
const NONE: Manager = Manager {
    runs: false,
    move_resize: false,
    maximize: false,
    front: false,
};

const MOVE: WindowChange = WindowChange::Move { x: -40, y: 80 };
const RESIZE: WindowChange = WindowChange::Resize {
    width: 900,
    height: 600,
};
const ALL: [WindowChange; 6] = [
    WindowChange::Front,
    MOVE,
    RESIZE,
    WindowChange::Minimize,
    WindowChange::Maximize,
    WindowChange::Restore,
];

fn window(state: WindowState, front: bool) -> Placed {
    Placed {
        state,
        bounds: Bounds {
            x: 10,
            y: 20,
            width: 300,
            height: 200,
        },
        front,
    }
}

fn normal() -> Placed {
    window(WindowState::Normal, false)
}

/// The code `request` refuses `to` with.
fn refused(to: WindowChange, was: &Placed, manager: Manager) -> ErrorCode {
    let refused = request(to, was, manager).expect_err("the request is refused");
    assert!(refused.message.contains("Nothing was asked"), "{refused:?}");
    refused.code
}

#[test]
fn a_window_manager_runs_only_while_its_check_window_names_itself() {
    let every = [303, 304, 305, 306, 307];
    assert_eq!(manager(Some(77), Some(77), &every, &ATOMS), FULL);
    // One that stopped leaves the root naming a window that is gone, or a
    // window another program got the id of.
    assert_eq!(manager(Some(77), None, &every, &ATOMS), NONE);
    assert_eq!(manager(Some(77), Some(78), &every, &ATOMS), NONE);
    assert_eq!(manager(None, None, &every, &ATOMS), NONE);
    assert_eq!(manager(Some(0), Some(0), &every, &ATOMS), NONE);
}

#[test]
fn a_window_manager_takes_only_what_it_lists_as_supported() {
    let only = |supported: &[u32]| manager(Some(9), Some(9), supported, &ATOMS);
    let runs = Manager { runs: true, ..NONE };
    assert_eq!(only(&[]), runs);
    let placed = only(&[303]);
    assert_eq!(
        placed,
        Manager {
            move_resize: true,
            ..runs
        }
    );
    // Maximize needs the state and both of its atoms.
    assert_eq!(only(&[304, 305]), runs);
    assert_eq!(only(&[305, 306]), runs);
    assert_eq!(
        only(&[306, 304, 305]),
        Manager {
            maximize: true,
            ..runs
        }
    );
    assert_eq!(
        only(&[307]),
        Manager {
            front: true,
            ..runs
        }
    );
}

#[test]
fn a_move_and_a_resize_place_the_window_itself_and_not_its_frame() {
    let moved = request(MOVE, &normal(), FULL).unwrap().unwrap();
    assert_eq!(
        moved,
        Request::Place {
            at: Some((-40, 80)),
            size: None,
            managed: true,
        }
    );
    // Static gravity (10), x and y given (bits 8 and 9), from a tool that
    // acts for the person (2 in bits 12 to 15); -40 by its bits.
    let flags = 10 | 1 << 8 | 1 << 9 | 2 << 12;
    let sent_move = Sent::Message(303, [flags, (-40_i32).cast_unsigned(), 80, 0, 0]);
    assert_eq!(sent(moved, &ATOMS), sent_move);

    let resized = request(RESIZE, &normal(), FULL).unwrap().unwrap();
    let flags = 10 | 1 << 10 | 1 << 11 | 2 << 12;
    assert_eq!(
        sent(resized, &ATOMS),
        Sent::Message(303, [flags, 0, 0, 900, 600])
    );
}

#[test]
fn with_no_window_manager_a_move_and_a_resize_configure_the_window() {
    let moved = request(MOVE, &normal(), NONE).unwrap().unwrap();
    let at = Some((-40, 80));
    assert_eq!(sent(moved, &ATOMS), Sent::Configure { at, size: None });
    let resized = request(RESIZE, &normal(), NONE).unwrap().unwrap();
    let size = Some((900, 600));
    assert_eq!(sent(resized, &ATOMS), Sent::Configure { at: None, size });
}

#[test]
fn with_no_window_manager_only_a_move_and_a_resize_are_asked() {
    let normal = normal();
    for to in [
        WindowChange::Front,
        WindowChange::Minimize,
        WindowChange::Maximize,
    ] {
        assert_eq!(refused(to, &normal, NONE), ErrorCode::Unsupported, "{to}");
    }
    // A restore of a window that is neither asks nothing, and needs none.
    let restore = request(WindowChange::Restore, &normal, NONE);
    assert_eq!(restore.unwrap(), None);
    for state in [WindowState::Minimized, WindowState::Maximized] {
        let was = window(state, false);
        let code = refused(WindowChange::Restore, &was, NONE);
        assert_eq!(code, ErrorCode::Unsupported, "{state:?}");
    }
}

#[test]
fn a_request_the_window_manager_does_not_list_is_unsupported() {
    let runs = Manager { runs: true, ..NONE };
    let normal = normal();
    for to in [MOVE, RESIZE, WindowChange::Maximize, WindowChange::Front] {
        assert_eq!(refused(to, &normal, runs), ErrorCode::Unsupported, "{to}");
    }
    // Minimize is ICCCM's, which every window manager is to take.
    let minimize = request(WindowChange::Minimize, &normal, runs);
    assert_eq!(minimize.unwrap(), Some(Request::Iconify));
}

#[test]
fn a_minimized_or_maximized_window_is_neither_moved_nor_resized() {
    for state in [WindowState::Minimized, WindowState::Maximized] {
        for front in [false, true] {
            let was = window(state, front);
            assert_eq!(request(MOVE, &was, FULL).unwrap(), None, "{state:?}");
            assert_eq!(request(RESIZE, &was, FULL).unwrap(), None, "{state:?}");
        }
    }
}

#[test]
fn a_window_already_as_asked_is_asked_nothing() {
    let cases = [
        (WindowChange::Front, window(WindowState::Normal, true)),
        (WindowChange::Front, window(WindowState::Maximized, true)),
        // A minimized window is not brought to the front.
        (WindowChange::Front, window(WindowState::Minimized, false)),
        (
            WindowChange::Minimize,
            window(WindowState::Minimized, false),
        ),
        (
            WindowChange::Maximize,
            window(WindowState::Maximized, false),
        ),
        (WindowChange::Restore, window(WindowState::Normal, false)),
    ];
    for (to, was) in cases {
        for manager in [FULL, NONE] {
            assert_eq!(request(to, &was, manager).unwrap(), None, "{to} {was:?}");
        }
    }
}

#[test]
fn minimize_maximize_and_the_front_are_the_messages_ewmh_and_icccm_name() {
    let asked = |to, was: &Placed| sent(request(to, was, FULL).unwrap().unwrap(), &ATOMS);
    let normal = normal();
    // WM_CHANGE_STATE to IconicState (3).
    let minimized = asked(WindowChange::Minimize, &normal);
    assert_eq!(minimized, Sent::Message(311, [3, 0, 0, 0, 0]));
    // _NET_WM_STATE_ADD (1) of both maximized atoms, from a tool (2).
    let maximized = asked(WindowChange::Maximize, &normal);
    assert_eq!(maximized, Sent::Message(304, [1, 305, 306, 2, 0]));
    // _NET_ACTIVE_WINDOW from a tool (2), at CurrentTime (0).
    let front = asked(WindowChange::Front, &normal);
    assert_eq!(front, Sent::Message(307, [2, 0, 0, 0, 0]));
}

#[test]
fn a_restore_maps_a_minimized_window_and_unmaximizes_a_maximized_one() {
    let asked = |state| {
        let was = window(state, false);
        sent(
            request(WindowChange::Restore, &was, FULL).unwrap().unwrap(),
            &ATOMS,
        )
    };
    assert_eq!(asked(WindowState::Minimized), Sent::Map);
    // _NET_WM_STATE_REMOVE (0) of both maximized atoms.
    assert_eq!(
        asked(WindowState::Maximized),
        Sent::Message(304, [0, 305, 306, 2, 0])
    );
}

#[test]
fn every_request_is_a_message_of_ours_or_a_request_on_the_window() {
    // Every message is a client message to the window manager or a request
    // on the window itself: none of them is input, in any state.
    for state in [
        WindowState::Normal,
        WindowState::Minimized,
        WindowState::Maximized,
    ] {
        for front in [false, true] {
            for to in ALL {
                let was = window(state, front);
                let Ok(Some(asked)) = request(to, &was, FULL) else {
                    continue;
                };
                match sent(asked, &ATOMS) {
                    Sent::Message(kind, _) => assert!((303..=311).contains(&kind), "{to}"),
                    Sent::Configure { .. } | Sent::Map => {}
                }
            }
        }
    }
}

#[test]
fn a_window_is_minimized_by_wm_state_and_maximized_by_both_atoms() {
    let read = |wm_state, ewmh: &[u32]| state(wm_state, ewmh, &ATOMS);
    assert_eq!(read(None, &[]), WindowState::Normal);
    // NormalState (1) and WithdrawnState (0).
    assert_eq!(read(Some(1), &[]), WindowState::Normal);
    assert_eq!(read(Some(0), &[]), WindowState::Normal);
    assert_eq!(read(Some(3), &[]), WindowState::Minimized);
    assert_eq!(read(Some(1), &[305, 306]), WindowState::Maximized);
    assert_eq!(read(None, &[306, 999, 305]), WindowState::Maximized);
    // Maximized one way only is neither.
    assert_eq!(read(Some(1), &[305]), WindowState::Normal);
    assert_eq!(read(Some(1), &[306]), WindowState::Normal);
    // Folded away while maximized reads as minimized.
    assert_eq!(read(Some(3), &[305, 306]), WindowState::Minimized);
}

#[test]
fn a_window_on_another_workspace_is_elsewhere_unless_it_is_on_every_one() {
    assert!(elsewhere(Some(1), Some(0)));
    assert!(!elsewhere(Some(0), Some(0)));
    assert!(!elsewhere(Some(0xFFFF_FFFF), Some(2)));
    // A window or a desktop that says nothing of workspaces.
    assert!(!elsewhere(None, Some(0)));
    assert!(!elsewhere(Some(1), None));
}

#[test]
fn a_maximize_is_read_back_only_once_the_size_has_moved_too() {
    let was = normal();
    // The atoms are set and the frame is still at its old size.
    let atoms_first = window(WindowState::Maximized, false);
    assert!(!settled(WindowChange::Maximize, &was, &atoms_first));
    let mut full = atoms_first;
    full.bounds = Bounds {
        x: 0,
        y: 19,
        width: 1280,
        height: 1005,
    };
    assert!(settled(WindowChange::Maximize, &was, &full));
    // Back from maximized: the state alone is not enough either.
    let restored_at_full_size = window(WindowState::Normal, false);
    let mut maximized = full;
    maximized.state = WindowState::Maximized;
    let mut still_full = restored_at_full_size;
    still_full.bounds = full.bounds;
    assert!(!settled(WindowChange::Restore, &maximized, &still_full));
    assert!(settled(
        WindowChange::Restore,
        &maximized,
        &restored_at_full_size
    ));
    // A change that keeps the size is read back by its state alone.
    let folded = window(WindowState::Minimized, false);
    assert!(settled(WindowChange::Minimize, &was, &folded));
}
