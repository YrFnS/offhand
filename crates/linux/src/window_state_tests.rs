use offhand_core::platform::WindowState;

use crate::window_request_tests::ATOMS;
use crate::window_state::marks;

/// `NormalState` and `IconicState` of `WM_STATE`.
const SHOWN: Option<u32> = Some(1);
const ICONIC: Option<u32> = Some(3);
const HIDDEN: u32 = 313;
const SHADED: u32 = 314;
const MAXIMIZED: [u32; 2] = [305, 306];

/// The state under a window manager that does not use the word for hidden.
fn plain(wm_state: Option<u32>, ewmh: &[u32]) -> WindowState {
    marks(wm_state, ewmh, &ATOMS).state(false, false)
}

#[test]
fn a_window_is_minimized_by_wm_state_and_maximized_by_both_atoms() {
    assert_eq!(plain(None, &[]), WindowState::Normal);
    // NormalState (1) and WithdrawnState (0).
    assert_eq!(plain(SHOWN, &[]), WindowState::Normal);
    assert_eq!(plain(Some(0), &[]), WindowState::Normal);
    assert_eq!(plain(ICONIC, &[]), WindowState::Minimized);
    assert_eq!(plain(SHOWN, &MAXIMIZED), WindowState::Maximized);
    assert_eq!(plain(None, &[306, 999, 305]), WindowState::Maximized);
    // Maximized one way only is neither.
    assert_eq!(plain(SHOWN, &[305]), WindowState::Normal);
    assert_eq!(plain(SHOWN, &[306]), WindowState::Normal);
    // Folded away while maximized reads as minimized.
    assert_eq!(plain(ICONIC, &MAXIMIZED), WindowState::Minimized);
}

#[test]
fn a_window_manager_that_says_hidden_is_believed_on_that_alone() {
    let read = |ewmh: &[u32]| marks(ICONIC, ewmh, &ATOMS).state(true, false);
    // On another workspace: not mapped, and not minimized.
    assert_eq!(read(&[]), WindowState::Normal);
    assert_eq!(read(&MAXIMIZED), WindowState::Maximized);
    assert_eq!(read(&[HIDDEN]), WindowState::Minimized);
    assert_eq!(read(&[HIDDEN, 305, 306]), WindowState::Minimized);
}

#[test]
fn a_rolled_up_window_is_not_minimized_while_its_frame_shows() {
    // Whether its window manager says that it is hidden, or that it is
    // iconic and nothing more.
    for (ewmh, hides) in [
        (vec![SHADED, HIDDEN], true),
        (vec![SHADED], true),
        (vec![SHADED], false),
    ] {
        let marks = marks(ICONIC, &ewmh, &ATOMS);
        assert!(marks.rolled);
        assert_eq!(marks.state(hides, true), WindowState::Normal, "{ewmh:?}");
    }
    // Rolled up and then minimized.
    let both = marks(ICONIC, &[SHADED, HIDDEN], &ATOMS);
    assert_eq!(both.state(true, false), WindowState::Minimized);
}
