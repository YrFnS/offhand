//! Which call makes the platform of a run on each desktop. Neither call is
//! made here: a run on the agent's own desktop that got the person's
//! platform would act on the person's windows, and one on the person's that
//! got the other would make a desktop nobody asked for.

use std::ptr::fn_addr_eq;

use offhand_core::desktop::Desktop;
use offhand_windows::WindowsPlatform;

use crate::this_os::{Maker, maker};

#[test]
fn each_desktop_gets_the_platform_made_for_it() {
    let persons: Maker = WindowsPlatform::new;
    let own: Maker = WindowsPlatform::on_own_desktop;
    assert!(!fn_addr_eq(persons, own), "the two are one call");
    assert!(fn_addr_eq(maker(Desktop::Own), own), "the agent's own");
    assert!(fn_addr_eq(maker(Desktop::Person), persons), "the person's");
}

/// The watch window is not made here either: only who asks for it.
#[test]
fn the_watch_window_is_asked_for_on_the_agents_own_desktop_unless_turned_off() {
    use offhand_core::config::Config;

    use crate::this_os::asks;

    let shown = Config::default();
    assert!(shown.watch.show, "it is on by default");
    let mut hidden = Config::default();
    hidden.watch.show = false;
    assert_eq!(asks(&shown, Desktop::Own, false), Some(true));
    assert_eq!(asks(&shown, Desktop::Own, true), Some(false), "--no-watch");
    assert_eq!(
        asks(&hidden, Desktop::Own, false),
        Some(false),
        "the setting"
    );
    // The person's desktop, which is also where a dry run and the
    // read-only server are: there is nothing to show, whatever is asked.
    for no_watch in [false, true] {
        assert_eq!(asks(&shown, Desktop::Person, no_watch), None);
        assert_eq!(asks(&hidden, Desktop::Person, no_watch), None);
    }
}

#[test]
fn a_watch_window_is_made_only_when_asked_for_and_one_that_failed_is_not_called_shown() {
    use std::cell::Cell;

    use offhand_core::desktop::Shown;
    use offhand_core::error::{Error, ErrorCode};

    use crate::this_os::shown;

    // Counts the calls that would make the window.
    let made = Cell::new(0);
    let make = |result: Result<(), Error>| {
        made.set(made.get() + 1);
        result
    };
    // The person's desktop, and a run that turned it off: none is made.
    assert_eq!(shown(None, || make(Ok(()))), None);
    assert_eq!(shown(Some(false), || make(Ok(()))), Some(Shown::Off));
    assert_eq!(made.get(), 0, "a watch window nobody asked for was made");
    // Asked for: made once, and what is said is what became of it.
    assert_eq!(shown(Some(true), || make(Ok(()))), Some(Shown::Yes));
    assert_eq!(made.get(), 1);
    let failed = Error::new(ErrorCode::Io, "Windows could not make the watch window: no");
    let said = shown(Some(true), || make(Err(failed.clone())));
    assert_eq!(said, Some(Shown::Failed(failed.message)));
}
