//! Which window may be brought to the front, by what Windows says of the
//! virtual desktop it is on.

use offhand_core::error::ErrorCode;
use windows::Win32::Foundation::E_FAIL;

use crate::virtual_desktop::seen;

#[test]
fn a_window_of_another_virtual_desktop_is_refused_the_front() {
    let refused = seen(Ok(false), || false).expect_err("it is on another");
    assert_eq!(refused.code, ErrorCode::Refused);
    assert!(refused.message.contains("another virtual desktop"));
    // The shell's word counts, whatever the compositor says.
    assert_eq!(seen(Ok(true), || true), Ok(()));
}

#[test]
fn where_the_shell_does_not_say_a_window_that_is_hidden_is_refused() {
    let silent = || Err(E_FAIL.into());
    assert_eq!(seen(silent(), || false), Ok(()));
    let refused = seen(silent(), || true).expect_err("it is hidden");
    assert_eq!(refused.code, ErrorCode::Refused);
}
