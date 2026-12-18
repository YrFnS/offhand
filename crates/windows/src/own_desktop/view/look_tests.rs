//! How the watch window is put in its place: never by a call that could
//! activate it.

use windows::Win32::UI::WindowsAndMessaging::{
    HWND_TOP, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOZORDER, SWP_SHOWWINDOW,
};

use super::look::placing;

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
