//! What is held of a GTK 4 window, on a real X server: the sample of
//! `toolkit_live_tests` is read, with no place for anything in it, and two
//! windows of it under one title are both refused. The read prints which
//! GTK the sample is, as the sample says it. A GTK that answers in
//! another way, or a rule of `frame` that no longer holds, fails these.
//! Ignored by default; `platform_tests` says how to run them, and
//! `toolkit_live_tests` what the sample needs.

use offhand_core::error::ErrorCode;
use offhand_core::platform::{Platform, Window};

use crate::platform_tests::{platform, turn, wait_for, window_manager};
use crate::toolkit_live_tests::{gtk4, gtk4_twins, opened, told};
use crate::tree_tests::flat;

#[test]
#[ignore = "starts a window manager and a GTK 4 app on the X display"]
fn a_gtk4_window_is_read_with_no_place_for_what_is_in_it() {
    let Some(mut kit) = gtk4() else {
        return;
    };
    let _turn = turn();
    let mut platform = platform();
    let _window_manager = window_manager(&mut platform);
    let opened = opened(&mut platform, &mut kit);
    let (sample, _, read) = opened.expect("gtk4: the window of the sample is listed");
    let tree = read.expect("gtk4: the window of the sample is read");
    // The sample wrote down which GTK it is.
    let (version, told) = (sample.seen(), told(&tree));
    println!("RAN: gtk4: {version:?}: the window is read: {told}");
    let all = flat(&tree);
    for name in ["Press", "Greyed", "Agree"] {
        let read = all.iter().any(|one| one.name == name);
        assert!(read, "gtk4: the read has the control {name}");
    }
    // GTK 4 says of each that it is at the corner of the screen.
    let placed = all.iter().filter(|one| one.bounds.is_some()).count();
    assert_eq!(placed, 0, "gtk4: nothing in the window is given a place");
}

#[test]
#[ignore = "starts a window manager and a GTK 4 app with two windows on the X display"]
fn two_gtk4_windows_of_one_title_are_both_refused() {
    let Some(mut kit) = gtk4_twins() else {
        return;
    };
    let _turn = turn();
    let mut platform = platform();
    let _window_manager = window_manager(&mut platform);
    let opened = opened(&mut platform, &mut kit);
    let (_sample, window, _) = opened.expect("gtk4: a window of the two is listed");
    // Once the window manager lists both, neither is read: nothing says
    // which of the two frames of that name is which window.
    let twins = wait_for(|| {
        let listed = platform.windows().ok()?;
        let twins = listed.into_iter().filter(|one| one.title == window.title);
        let twins: Vec<Window> = twins.collect();
        (twins.len() == 2).then_some(twins)
    });
    for twin in twins.expect("gtk4: the window manager lists both windows") {
        let read = platform.snapshot(twin.handle);
        let refused = read.expect_err("gtk4: a window of two with one title is not read");
        assert_eq!(refused.code, ErrorCode::Unsupported, "{refused}");
        println!("RAN: gtk4: a window of two with one title is refused: {refused}");
    }
}
