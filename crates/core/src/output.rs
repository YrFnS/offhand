//! The JSON envelope every command prints with `--json`.

use serde_json::{Value, json};

use crate::error::Error;

/// Bumped when the envelope changes shape.
pub const ENVELOPE_VERSION: u32 = 1;

pub fn success(command: &str, data: Value) -> Value {
    json!({
        "version": ENVELOPE_VERSION,
        "ok": true,
        "command": command,
        "data": data,
    })
}

pub fn failure(command: &str, error: &Error) -> Value {
    json!({
        "version": ENVELOPE_VERSION,
        "ok": false,
        "command": command,
        "error": {
            "code": error.code.as_str(),
            "message": error.message,
        },
    })
}
