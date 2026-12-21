//! Which windows a window owns: the walk up its owners, the process that
//! made both, and what Windows itself says of two windows this test makes.
//! Those two are never shown, and nothing is asked of any other window.

use std::ffi::c_void;

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WS_POPUP,
};
use windows::core::w;

use super::owned::{above, leads, owns, same_maker};
use crate::listed::{Owner, Seen};

/// A handle with this number. No call is made with it.
fn window(number: usize) -> HWND {
    HWND(number as *mut c_void)
}

/// Who owns whom in these tests: 2 and 3 are a menu and a dialog of 1, 4
/// is a dialog of 3, 5 is a window of its own, 6 a dialog of 5, and 8 and
/// 9 own each other.
fn owner_of(of: HWND) -> HWND {
    let owner = match of.0 as usize {
        2 | 3 => 1,
        4 => 3,
        6 => 5,
        8 => 9,
        9 => 8,
        _ => 0,
    };
    window(owner)
}

#[test]
fn a_window_is_owned_when_its_owners_lead_to_the_listed_window() {
    let session = window(1);
    for owned in [2, 3, 4] {
        assert!(leads(window(owned), session, owner_of), "{owned}");
    }
    // Itself, a window of its own, another window's dialog, no window.
    for other in [1, 5, 6, 0, 7] {
        assert!(!leads(window(other), session, owner_of), "{other}");
    }
    // Owning is one way: a dialog does not own the window behind it.
    assert!(!leads(session, window(3), owner_of));
    assert!(!leads(window(3), window(4), owner_of));
}

#[test]
fn the_walk_up_the_owners_ends() {
    // Two windows that own each other lead to no third.
    assert!(!leads(window(8), window(1), owner_of));
    // And a chain longer than the walk goes is not followed to its end.
    let below = |of: HWND| window((of.0 as usize).saturating_sub(1));
    assert!(leads(window(9), window(1), below));
    assert!(!leads(window(10), window(1), below));
}

#[test]
fn only_a_window_of_the_same_process_is_owned() {
    let app = Owner {
        process: 4120,
        started: 133_800_000_000_000_000,
    };
    let other = Owner {
        process: 9044,
        ..app
    };
    // A later process that Windows gave the id of the first to.
    let later = Owner {
        started: app.started + 1,
        ..app
    };
    assert!(same_maker(Seen::Owned(app), Seen::Owned(app)));
    for theirs in [
        Seen::Owned(other),
        Seen::Owned(later),
        Seen::Gone,
        Seen::Unopened,
    ] {
        assert!(!same_maker(theirs, Seen::Owned(app)), "{theirs:?}");
        assert!(!same_maker(Seen::Owned(app), theirs), "{theirs:?}");
    }
    // Two windows Windows names no process for are not known to be one's.
    assert!(!same_maker(Seen::Unopened, Seen::Unopened));
    assert!(!same_maker(Seen::Gone, Seen::Gone));
}

/// A window of this process that is never shown, owned by `owner`.
fn hidden(owner: Option<HWND>) -> HWND {
    // SAFETY: the class is one Windows registers for every process, the
    // title is a static string, and no pointer outlives the call.
    let made = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("STATIC"),
            w!("offhand test"),
            WS_POPUP,
            0,
            0,
            10,
            10,
            owner,
            None,
            None,
            None,
        )
    };
    made.expect("Windows makes a window that is not shown")
}

#[test]
fn windows_says_who_owns_a_window_and_a_hidden_one_is_not_owned() {
    let main = hidden(None);
    let dialog = hidden(Some(main));
    let nested = hidden(Some(dialog));
    let apart = hidden(None);

    assert_eq!(above(dialog), main);
    assert!(above(main).is_invalid());
    assert!(leads(dialog, main, above));
    assert!(leads(nested, main, above));
    assert!(!leads(apart, main, above));
    assert!(!leads(main, dialog, above));
    // The whole rule: none of them shows, so none is owned.
    assert!(!owns(main, dialog));
    assert!(!owns(main, apart));
    assert!(!owns(main, main));

    // SAFETY: each is a window this thread made, destroyed once. An owner
    // takes the windows it owns with it.
    unsafe {
        DestroyWindow(nested).expect("the window is this thread's");
        assert!(above(nested).is_invalid());
        DestroyWindow(main).expect("the window is this thread's");
        DestroyWindow(apart).expect("the window is this thread's");
    }
    // A handle that names no window any more has no owner.
    assert!(above(dialog).is_invalid());
    assert!(!leads(dialog, main, above));
    assert!(!owns(main, dialog));
}
