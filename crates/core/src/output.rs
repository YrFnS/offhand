//! The JSON envelope every command prints with `--json`.

use serde_json::{Value, json};

use crate::error::Error;

/// Bumped when the envelope changes shape.
pub const ENVELOPE_VERSION: u32 = 1;

/// A command that has `data` to show. `ok` is whether it ends with 0: one
/// that ends with 1 keeps its `data`, which says why.
pub fn shown(command: &str, ok: bool, data: Value) -> Value {
    json!({
        "version": ENVELOPE_VERSION,
        "ok": ok,
        "command": command,
        "data": data,
    })
}

pub fn success(command: &str, data: Value) -> Value {
    shown(command, true, data)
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
