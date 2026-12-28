//! The JSON envelope and the error codes are a contract.

use offhand_core::error::{Error, ErrorCode};
use offhand_core::output::{failure, shown, success};
use serde_json::json;

#[test]
fn error_codes_keep_their_names() {
    let names = [
        (ErrorCode::InvalidArgs, "invalid_args"),
        (ErrorCode::InvalidCommand, "invalid_command"),
        (ErrorCode::InvalidConfig, "invalid_config"),
        (ErrorCode::Io, "io"),
        (ErrorCode::NeedsConfirm, "needs_confirm"),
        (ErrorCode::NeedsDrive, "needs_drive"),
        (ErrorCode::PermissionMissing, "permission_missing"),
        (ErrorCode::Refused, "refused"),
        (ErrorCode::StaleRef, "stale_ref"),
        (ErrorCode::Unsupported, "unsupported"),
    ];
    for (code, name) in names {
        assert_eq!(code.as_str(), name);
    }
}

#[test]
fn the_envelope_keeps_its_shape() {
    assert_eq!(
        success("act", json!({ "steps": [] })),
        json!({ "version": 1, "ok": true, "command": "act", "data": { "steps": [] } })
    );
    // A command that ends with 1 and has something to show keeps it.
    assert_eq!(
        shown("act", false, json!({ "steps": [] })),
        json!({ "version": 1, "ok": false, "command": "act", "data": { "steps": [] } })
    );
    assert_eq!(
        failure("act", &Error::new(ErrorCode::Io, "disk full")),
        json!({
            "version": 1,
            "ok": false,
            "command": "act",
            "error": { "code": "io", "message": "disk full" },
        })
    );
}

#[test]
fn an_error_message_is_bounded() {
    let error = Error::new(ErrorCode::InvalidCommand, "x".repeat(10_000));
    assert!(error.message.chars().count() <= 501);
    assert!(error.message.ends_with('…'));
}
