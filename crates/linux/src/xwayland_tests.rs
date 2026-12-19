//! The decision to refuse XWayland. It was not run on an XWayland server:
//! none is available to the tests, which must not touch a person's desktop.

use offhand_core::error::ErrorCode;

use crate::xwayland::refusal;

#[test]
fn an_x_server_that_is_not_xwayland_is_not_refused() {
    refusal(false).expect("a plain X server");
}

#[test]
fn xwayland_is_unsupported_and_the_message_says_why_and_what_to_do() {
    let refused = refusal(true).expect_err("XWayland");
    assert_eq!(refused.code, ErrorCode::Unsupported);
    assert!(refused.message.contains("XWayland"), "{refused:?}");
    assert!(refused.message.contains("stop key"), "{refused:?}");
    assert!(refused.message.contains("X11 session"), "{refused:?}");
}
