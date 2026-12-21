//! Keys for an element its parent window draws: for which frameworks they
//! are posted at all, and that nothing is posted until the element reads
//! as the one with the keyboard. Nothing here asks an app anything.

use std::time::Duration;

use offhand_core::error::{Error, ErrorCode};

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::{
    UIA_CONTROLTYPE_ID, UIA_DocumentControlTypeId, UIA_EditControlTypeId, UIA_GroupControlTypeId,
    UIA_PaneControlTypeId, UIA_ToolBarControlTypeId, UIA_WindowControlTypeId,
};

use super::drawn::{Step, drawn_by, drawn_there, shown, waited};

/// An element on the way up that is no window, and one that is `window`.
fn drawn(kind: UIA_CONTROLTYPE_ID) -> Result<Step, Error> {
    Ok((kind, HWND::default()))
}

fn window(kind: UIA_CONTROLTYPE_ID, number: usize) -> Result<Step, Error> {
    Ok((kind, HWND(number as *mut std::ffi::c_void)))
}

#[test]
fn an_element_is_of_a_page_when_a_document_is_between_it_and_its_window() {
    let (edit, group, document) = (
        UIA_EditControlTypeId,
        UIA_GroupControlTypeId,
        UIA_DocumentControlTypeId,
    );
    let pane = || window(UIA_PaneControlTypeId, 7);
    let top = || window(UIA_WindowControlTypeId, 9);
    // A field of a page, of a frame inside a page, and the page itself.
    let field = [drawn(edit), drawn(group), drawn(document), pane(), top()];
    assert_eq!(
        drawn_by(field.into_iter()),
        Ok((pane().unwrap().1, Some(2)))
    );
    let framed = [
        drawn(edit),
        drawn(document),
        drawn(group),
        drawn(document),
        pane(),
    ];
    // The topmost document is the page: its address is the one shown.
    assert_eq!(
        drawn_by(framed.into_iter()),
        Ok((pane().unwrap().1, Some(3)))
    );
    let page = [drawn(document), pane()];
    assert_eq!(drawn_by(page.into_iter()), Ok((pane().unwrap().1, Some(0))));
    // The address bar: the browser draws it, and no document is above it.
    let bar = [
        drawn(edit),
        drawn(group),
        drawn(UIA_ToolBarControlTypeId),
        top(),
    ];
    assert_eq!(drawn_by(bar.into_iter()), Ok((top().unwrap().1, None)));
    // A document above the window that draws the element is not its page.
    let outside = [drawn(edit), top(), drawn(document), pane()];
    assert_eq!(drawn_by(outside.into_iter()), Ok((top().unwrap().1, None)));
}

#[test]
fn an_element_with_no_window_above_it_is_gone_and_a_failed_read_is_its_own_error() {
    let nowhere = [
        drawn(UIA_EditControlTypeId),
        drawn(UIA_DocumentControlTypeId),
    ];
    let gone = drawn_by(nowhere.into_iter()).expect_err("no window draws it");
    assert_eq!(gone.code, ErrorCode::StaleRef);
    let failed = || Error::new(ErrorCode::Io, "the app did not answer");
    let broken = [
        drawn(UIA_EditControlTypeId),
        Err(failed()),
        window(UIA_PaneControlTypeId, 7),
    ];
    assert_eq!(drawn_by(broken.into_iter()), Err(failed()));
}

#[test]
fn keys_are_posted_for_what_a_parent_draws_only_where_a_run_showed_where_they_go() {
    assert!(shown("Chrome"));
    // WPF, the system's controls, Firefox's engine, and no framework named.
    for framework in ["WPF", "Win32", "XAML", "WinForm", "Gecko", "chrome", ""] {
        assert!(!shown(framework), "{framework}");
    }
}

#[test]
fn an_element_that_another_window_on_the_desktop_draws_gets_no_key() {
    let unasked = || -> Result<bool, Error> { panic!("the window's tree was searched") };
    // The session's window draws it, shown or not.
    assert_eq!(drawn_there(true, true, unasked), Ok(()));
    assert_eq!(drawn_there(true, false, unasked), Ok(()));
    let refused = drawn_there(false, true, unasked);
    let refused = refused.expect_err("a menu's window is not the session's");
    assert_eq!(refused.code, ErrorCode::Refused);
    assert!(refused.message.contains("Nothing was posted"), "{refused}");
    assert!(refused.message.contains("`click #N`"), "{refused}");
}

#[test]
fn a_page_whose_window_is_put_away_gets_keys_only_while_the_sessions_window_lists_it() {
    // The page the window shows, put away after it went to another address.
    assert_eq!(drawn_there(false, false, || Ok(true)), Ok(()));
    // A tab in the background: its keys would go to the tab in front.
    let refused = drawn_there(false, false, || Ok(false));
    let refused = refused.expect_err("the window does not show this page");
    assert_eq!(refused.code, ErrorCode::Refused);
    assert!(refused.message.contains("Nothing was posted"), "{refused}");
    assert!(refused.message.contains("Observe again"), "{refused}");
    // A search that failed is its own error, and lets nothing through.
    let failed = || Error::new(ErrorCode::Io, "the app did not answer");
    assert_eq!(drawn_there(false, false, || Err(failed())), Err(failed()));
}

#[test]
fn an_element_that_reads_as_having_the_keyboard_is_waited_for_no_longer() {
    let mut reads = 0;
    let at_once = waited(
        || {
            reads += 1;
            Ok(true)
        },
        Duration::from_secs(60),
    );
    assert_eq!((at_once, reads), (Ok(()), 1));

    // It reads so only at the third look: the ask is answered a little late.
    let mut reads = 0;
    let late = waited(
        || {
            reads += 1;
            Ok(reads == 3)
        },
        Duration::from_secs(60),
    );
    assert_eq!((late, reads), (Ok(()), 3));
}

#[test]
fn an_element_that_never_reads_as_having_the_keyboard_is_refused() {
    for wait in [Duration::ZERO, Duration::from_millis(20)] {
        let mut reads = 0;
        let never = waited(
            || {
                reads += 1;
                Ok(false)
            },
            wait,
        );
        let refused = never.expect_err("it never took the keyboard");
        assert_eq!(refused.code, ErrorCode::Refused);
        assert!(refused.message.contains("Nothing was posted"), "{refused}");
        assert!(refused.message.contains("`set #N \"text\"`"), "{refused}");
        // It was read once at least, however short the wait.
        assert!(reads >= 1, "{wait:?}");
    }
}

#[test]
fn a_read_that_fails_ends_the_wait_with_its_own_error() {
    let gone = || Error::new(ErrorCode::StaleRef, "the element no longer exists");
    let mut reads = 0;
    let failed = waited(
        || {
            reads += 1;
            if reads == 2 { Err(gone()) } else { Ok(false) }
        },
        Duration::from_secs(60),
    );
    assert_eq!((failed, reads), (Err(gone()), 2));
}
