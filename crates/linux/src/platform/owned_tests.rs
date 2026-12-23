//! Which window owns which, and dialogs of the test's own on a real X
//! server under openbox. The second is ignored by default; `platform_tests`
//! says how to run it and what it needs.

use offhand_core::actions::WindowChange;
use offhand_core::platform::{Platform, WindowHandle};
use x11rb::protocol::xproto::{
    AtomEnum, ChangeWindowAttributesAux, ConnectionExt as _, PropMode, Window as Id,
};
use x11rb::wrapper::ConnectionExt as _;

use super::owned::owner;
use crate::LinuxPlatform;
use crate::capture_tests::{done, listed, stay_connected};
use crate::platform_tests::{PATIENCE, platform, turn, wait_for, window_manager};
use crate::window_control_tests::{made, shown};
use crate::x11::Desktop;

#[test]
fn the_owner_is_at_the_end_of_the_owners_and_a_ring_has_none() {
    // A window, its dialog, and a dialog of that; two that name each other;
    // one that names itself.
    let above = [None, Some(0), Some(1), Some(4), Some(3), Some(5)];
    let found: Vec<Option<usize>> = (0..above.len()).map(|at| owner(at, &above)).collect();
    assert_eq!(found, [None, Some(0), Some(0), None, None, None]);
}

pub(super) fn dialog_of(own: &Desktop, window: Id, of: Id) {
    let (property, kind) = (AtomEnum::WM_TRANSIENT_FOR, AtomEnum::WINDOW);
    let conn = own.conn();
    done(conn.change_property32(PropMode::REPLACE, window, property, kind, &[of]));
}

/// A window of the test's own at 100,100 that no window manager manages, as
/// a menu is, naming `of` as the window it is of.
pub(super) fn popup_of(own: &Desktop, of: Id) -> Id {
    let (window, look) = (made(own, 0), ChangeWindowAttributesAux::new());
    let unmanaged = look.override_redirect(1);
    done(own.conn().change_window_attributes(window, &unmanaged));
    dialog_of(own, window, of);
    done(own.conn().map_window(window));
    window
}

#[test]
#[ignore = "starts a window manager on the X display and opens dialogs of its own"]
fn a_dialog_is_owned_by_its_window_which_has_the_keyboard_while_the_dialog_does() {
    let _turn = turn();
    stay_connected();
    let mut platform = platform();
    let own = Desktop::open(PATIENCE).expect("a connection of the test's own");
    // Which display a window's number is of: two displays give out the same.
    assert_eq!(platform.display_number(), Some(own.number));
    let all = [shown(&own), shown(&own), shown(&own), shown(&own)];
    let [main, dialog, deeper, other] = all;
    dialog_of(&own, dialog, main);
    dialog_of(&own, deeper, dialog);
    let _window_manager = window_manager(&mut platform);
    let handle = |id: Id| WindowHandle(id.into());
    for id in [main, other] {
        listed(&mut platform, |window| window.handle == handle(id));
    }

    let windows = platform.windows().expect("the windows are listed");
    let shows = |id: Id| windows.iter().any(|window| window.handle == handle(id));
    assert_eq!(all.map(shows), [true, false, false, true]);
    // A window manager keeps a dialog above the window it is of.
    let owned = wait_for(|| {
        let owned = platform.owned(handle(main)).ok()?;
        (owned == [handle(deeper), handle(dialog)]).then_some(())
    });
    assert!(owned.is_some(), "{:?}", platform.owned(handle(main)));
    assert_eq!(platform.owned(handle(other)), Ok(Vec::new()));

    // Its window has the keyboard while either dialog does.
    for (front, holder) in [
        (dialog, main),
        (deeper, main),
        (other, other),
        (dialog, main),
    ] {
        let change = platform.window(handle(front), Some(WindowChange::Front));
        assert!(change.expect("a window comes forward").front);
        let windows = platform.windows().expect("the windows are listed");
        let focused = windows.iter().filter(|window| window.focused);
        let focused: Vec<WindowHandle> = focused.map(|window| window.handle).collect();
        assert_eq!(focused, [handle(holder)]);
        assert_eq!(platform.keyboard_in(handle(holder)), Ok(handle(front)));
        for id in [main, other] {
            let read = platform.window(handle(id), None).expect("a window is read");
            assert_eq!(read.front, id == holder);
        }
    }

    // A list the dialog drops down, and one that list opens, show at a
    // point for the dialog and for no other window.
    let list = popup_of(&own, dialog);
    for top in [list, popup_of(&own, list)] {
        let at = |platform: &mut LinuxPlatform, id| platform.popup_at(handle(id), 150, 150);
        assert_eq!(at(&mut platform, dialog), Ok(true), "{top}");
        assert_eq!(at(&mut platform, main), Ok(false), "{top}");
        assert_eq!(at(&mut platform, other), Ok(false), "{top}");
    }
    assert_eq!(platform.popup_at(handle(dialog), 900, 700), Ok(false));

    done(own.conn().destroy_window(deeper));
    done(own.conn().destroy_window(dialog));
    let gone = wait_for(|| platform.owned(handle(main)).ok()?.is_empty().then_some(()));
    assert!(gone.is_some(), "closed dialogs are owned no longer");
    println!("RAN: a dialog and a dialog of it were owned by their window, front first");
}
