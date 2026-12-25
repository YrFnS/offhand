//! Posted input: which messages a click, a text and a key become, and
//! what a post that Windows refuses answers. Nothing here posts a message.

use std::ffi::c_void;

use offhand_core::actions::{Key, Modifiers, NamedKey};
use offhand_core::error::ErrorCode;
use windows::Win32::Foundation::{
    ERROR_ACCESS_DENIED, ERROR_INVALID_WINDOW_HANDLE, ERROR_NOT_ENOUGH_QUOTA, HWND, POINT, RECT,
    WIN32_ERROR,
};
use windows::Win32::UI::WindowsAndMessaging::{
    WM_CHAR, WM_KEYDOWN, WM_KEYUP, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONUP, WM_MOUSEMOVE,
    WM_MOUSEWHEEL, WM_RBUTTONUP,
};

use crate::post::click::{place, shows};
use crate::post::{
    Message, guarded, of_window, only_there, pressed, put, queued, receiver, send, typed,
};

const ENTER: usize = 0x0D;

fn refused(error: WIN32_ERROR) -> windows::core::Result<()> {
    Err(windows::core::Error::from_hresult(error.to_hresult()))
}

#[test]
fn nothing_is_posted_from_a_platform_on_the_persons_desktop() {
    assert_eq!(only_there(Some(())), Ok(()));
    let refused = only_there::<()>(None).expect_err("the person's desktop takes no message");
    assert_eq!(refused.code, ErrorCode::Unsupported);
    assert!(refused.message.contains("the agent's own desktop only"));
}

#[test]
fn a_text_is_one_message_for_each_utf16_unit_and_enter_for_a_line_break() {
    let character = |unit: u16| (WM_CHAR, usize::from(unit), 1);
    let typed = typed("aé\t😀\n").expect("every character can be typed");
    let (characters, enter) = typed.split_at(5);
    // The last character is outside the first 65536: two units.
    let units: Vec<Message> = "aé\t😀".encode_utf16().map(character).collect();
    assert_eq!(characters, units);
    let [down, up] = enter else {
        panic!("a line break is one press: {enter:?}");
    };
    assert_eq!((down.0, down.1), (WM_KEYDOWN, ENTER));
    assert_eq!((up.0, up.1), (WM_KEYUP, ENTER));
}

#[test]
fn a_control_character_stops_the_whole_text() {
    let refused = typed("ab\u{1b}c").expect_err("Esc is a key, not a character");
    assert_eq!(refused.code, ErrorCode::Unsupported);
    assert!(refused.message.contains("key line"), "{refused}");
}

#[test]
fn a_key_is_a_press_and_a_release_with_its_code() {
    let [down, up] = pressed(Key::Named(NamedKey::Backspace)).expect("Backspace has a code");
    assert_eq!((down.0, down.1), (WM_KEYDOWN, 0x08));
    assert_eq!((up.0, up.1), (WM_KEYUP, 0x08));
    // One press, and no mark of an extended key or of a key that was down.
    assert_eq!(down.2 & 0xFFFF, 1);
    assert_eq!(down.2 >> 24, 0);
    // The release says the key was down and goes up.
    assert_eq!(up.2 >> 30, 0b11);
    assert_eq!(up.2 & 0x3FFF_FFFF, down.2);

    let [delete, _] = pressed(Key::Named(NamedKey::Delete)).expect("Delete has a code");
    assert_eq!((delete.2 >> 24) & 1, 1, "Delete is an extended key");
    let no_code = pressed(Key::Char('é')).expect_err("its key depends on the layout");
    assert_eq!(no_code.code, ErrorCode::Unsupported);
}

#[test]
fn a_click_is_placed_in_the_client_area_or_not_at_all() {
    let client = RECT {
        left: 0,
        top: 0,
        right: 300,
        bottom: 200,
    };
    let at = |x, y| place(POINT { x, y }, client);
    assert_eq!(at(0, 0), Some(0));
    assert_eq!(at(299, 199), Some((199 << 16) | 299));
    // The frame: above, left of, right of and below the client area.
    for (x, y) in [(10, -1), (-1, 10), (300, 10), (10, 200)] {
        assert_eq!(at(x, y), None, "({x}, {y})");
    }
}

#[test]
fn a_full_queue_is_tried_again_and_another_refusal_says_how_much_was_queued() {
    let messages: Vec<Message> = (0..3).map(|unit| (WM_CHAR, unit, 1)).collect();

    // Full twice, then there is room: every message goes out once, in order.
    let (mut full, mut posted) = (2, Vec::new());
    let sent = send(&messages, |message| {
        if full > 0 {
            full -= 1;
            return refused(ERROR_NOT_ENOUGH_QUOTA);
        }
        posted.push(message);
        Ok(())
    });
    assert_eq!((sent, &posted), (Ok(()), &messages));

    for (error, code) in [
        (ERROR_ACCESS_DENIED, ErrorCode::PermissionMissing),
        (ERROR_INVALID_WINDOW_HANDLE, ErrorCode::Io),
    ] {
        let mut tried = 0;
        let stopped = send(&messages, |_| {
            tried += 1;
            if tried == 3 { refused(error) } else { Ok(()) }
        });
        let stopped = stopped.expect_err("Windows refused the third message");
        assert_eq!((stopped.code, tried), (code, 3), "{stopped}");
        assert!(stopped.message.contains("queued 2 of these 3"), "{stopped}");
    }
}

/// A handle with this number. No call is made with it.
fn window(number: usize) -> HWND {
    HWND(number as *mut c_void)
}

#[test]
fn text_and_keys_go_only_to_the_sessions_window_or_a_window_inside_it() {
    let (session, inside, other) = (window(7), window(8), window(9));
    // The window that is the element, then its top-level window.
    assert_eq!(receiver(inside, session, session), Ok(inside));
    assert_eq!(receiver(session, session, session), Ok(session));
    for (own, root) in [(other, other), (inside, other), (inside, window(0))] {
        let refused = receiver(own, root, session).expect_err("it is another window's");
        assert_eq!(refused.code, ErrorCode::Refused, "{own:?} in {root:?}");
        assert!(refused.message.contains("no keys were posted"), "{refused}");
    }
    // An element that is no window: whatever its root is said to be.
    for root in [window(0), session] {
        let none = receiver(window(0), root, session).expect_err("there is no window");
        assert_eq!(none.code, ErrorCode::Unsupported);
        assert!(none.message.contains("Nothing was posted"), "{none}");
        // It says what does work there.
        for works in ["`set #N \"text\"`", "`open \"https://...\"`"] {
            assert!(none.message.contains(works), "{none}");
        }
    }
}

#[test]
fn an_element_of_another_window_or_of_no_snapshot_is_a_stale_ref() {
    let (session, other) = (window(7), window(9));
    assert_eq!(
        of_window(Some((session, "element")), session),
        Ok("element")
    );
    for live in [Some((other, "element")), None] {
        let stale = of_window(live, session).expect_err("it is not the session's");
        assert_eq!(stale.code, ErrorCode::StaleRef, "{live:?}");
    }
}

#[test]
fn a_carriage_return_and_a_line_feed_are_each_enter_once() {
    let enter = pressed(Key::Named(NamedKey::Enter)).expect("Enter has a code");
    assert_eq!(typed("\r"), Ok(enter.to_vec()));
    assert_eq!(typed("\n"), Ok(enter.to_vec()));
}

#[test]
fn a_click_is_refused_where_another_window_shows_or_none() {
    let (session, other) = (window(7), window(9));
    assert_eq!(shows(session, session, (3, 4)), Ok(()));
    for top in [other, window(0)] {
        let refused = shows(top, session, (3, 4)).expect_err("it is not the session's");
        assert_eq!(refused.code, ErrorCode::Refused, "{top:?}");
        assert!(refused.message.contains("the point (3, 4)"), "{refused}");
        assert!(
            refused.message.ends_with("No click was posted"),
            "{refused}"
        );
    }
}

#[test]
fn before_a_message_is_queued_the_modifiers_are_looked_at_and_then_the_element_asked() {
    let ran = std::cell::RefCell::new(Vec::new());
    let step = |name: &'static str, answer: Result<(), offhand_core::error::Error>| {
        let ran = &ran;
        move || {
            ran.borrow_mut().push(name);
            answer
        }
    };
    let no = || offhand_core::error::Error::new(ErrorCode::Refused, "no");
    let all = guarded(
        step("plain", Ok(())),
        step("hold", Ok(())),
        step("send", Ok(())),
    );
    assert_eq!((all, ran.take()), (Ok(()), vec!["plain", "hold", "send"]));
    // A modifier held: the element is not asked, and nothing is queued.
    let held = guarded(
        step("plain", Err(no())),
        step("hold", Ok(())),
        step("send", Ok(())),
    );
    assert_eq!((held, ran.take()), (Err(no()), vec!["plain"]));
    let lost = guarded(
        step("plain", Ok(())),
        step("hold", Err(no())),
        step("send", Ok(())),
    );
    assert_eq!((lost, ran.take()), (Err(no()), vec!["plain", "hold"]));
}

/// A call can wait before a message, and the window can have gone to
/// another one meanwhile. Neither handle names a window, so what the look
/// lets through is refused by Windows itself.
#[test]
fn each_message_but_the_one_a_press_is_owed_looks_at_its_window_again() {
    let said = |message| {
        let refused = put(window(5), window(3), (message, 0, 0));
        refused.expect_err("no window is there").message()
    };
    for message in [WM_CHAR, WM_LBUTTONDOWN, WM_MOUSEMOVE, WM_MOUSEWHEEL] {
        assert!(said(message).contains("no longer the session's"));
    }
    for message in [WM_LBUTTONUP, WM_RBUTTONUP, WM_MBUTTONUP] {
        assert!(!said(message).contains("no longer the session's"));
    }
}

/// The one place that posts a message, for a click as for a text and a
/// key, asks the look first: a handle that names no window has no thread
/// to share with, so the look refuses, where the post alone would have
/// answered `stale_ref`.
#[test]
fn the_one_place_that_posts_looks_at_the_modifiers_first() {
    let nowhere = HWND(3 as *mut c_void);
    let mut asked = false;
    let hold = || {
        asked = true;
        Ok(())
    };
    // A message that does nothing, should it ever be queued.
    let refused = queued(nowhere, nowhere, (&[(0, 0, 0)], Modifiers::default()), hold)
        .expect_err("no window is there");
    assert_eq!(refused.code, ErrorCode::Refused, "{refused}");
    assert!(refused.message.contains("share the input"), "{refused}");
    assert!(!asked, "the element was asked after the look refused");
    let source = include_str!("post.rs");
    assert_eq!(
        source.matches("PostMessageW(").count(),
        1,
        "one place posts"
    );
}
