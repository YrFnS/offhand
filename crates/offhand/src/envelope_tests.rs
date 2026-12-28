//! The JSON envelope's `ok` and the exit code say the same of a command.

use offhand_core::error::{Error, ErrorCode};
use serde_json::{Value, json};

use crate::envelope::ending;

fn shown() -> Result<(String, Value), Error> {
    Ok(("one line\n".to_owned(), json!({ "lines": 1 })))
}

#[test]
fn a_command_that_did_what_it_was_asked_is_ok_and_ends_with_zero() {
    let (text, envelope, code) = ending("act", shown(), true);
    assert_eq!(text.unwrap(), "one line\n");
    assert_eq!(
        envelope,
        json!({ "version": 1, "ok": true, "command": "act", "data": { "lines": 1 } })
    );
    assert_eq!(code, 0);
}

#[test]
fn a_command_that_failed_with_something_to_show_is_not_ok_and_keeps_it() {
    let (text, envelope, code) = ending("act", shown(), false);
    // The text is printed as it is: only the code says that it failed.
    assert_eq!(text.unwrap(), "one line\n");
    assert_eq!(
        envelope,
        json!({ "version": 1, "ok": false, "command": "act", "data": { "lines": 1 } })
    );
    assert_eq!(code, 1);
}

#[test]
fn an_error_is_not_ok_whatever_was_said_of_the_result() {
    for good in [true, false] {
        let failed = Err(Error::new(ErrorCode::Io, "disk full"));
        let (text, envelope, code) = ending("act", failed, good);
        assert_eq!(text.unwrap_err().code, ErrorCode::Io);
        assert_eq!(
            envelope,
            json!({
                "version": 1,
                "ok": false,
                "command": "act",
                "error": { "code": "io", "message": "disk full" },
            })
        );
        assert_eq!(code, 1, "{good}");
    }
}
