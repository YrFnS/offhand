//! What `tools/list` says beyond the usual on a server that works on both
//! desktops.

use serde_json::{Value, json};

/// What the argument `desktop` of `observe` may be.
pub const DESKTOPS: [&str; 2] = ["own", "person"];

const OBSERVE: &str = " This server works on two desktops: the person's, with the windows they \
    have open, and the agent's own, which starts empty and which their screen does not show. It \
    looks on both, and the answer says on which the window is. When both have one it is the \
    agent's own, and `desktop` reads the other. Each desktop has its own windows, as said above; \
    a later call that names none is for the window of the call before it.";

const ACT: &str = " The number of the snapshot says which desktop the lines go to. An app the \
    person has open needs no `open`: observe it and pass the number that gave. `open` with \
    `snapshot` 0 opens on the agent's own desktop. With a number of the person's desktop it \
    opens there, in auto and drive mode only: background mode answers `needs_drive`. The \
    server's mode is for the person's desktop: the agent's own is worked in background mode, so \
    a line there never uses their mouse and keyboard.";

const STATUS: &str = " It says so for each of the two desktops.";

/// `list`, the answer to `tools/list` of any server, with what a caller has
/// to know of the two desktops.
pub fn taught(mut list: Value) -> Value {
    for tool in list["tools"].as_array_mut().into_iter().flatten() {
        let more = match tool["name"].as_str() {
            Some("observe") => {
                tool["inputSchema"]["properties"]["desktop"] = json!({
                    "type": "string",
                    "enum": DESKTOPS,
                    "description": "Look on this desktop alone: `own`, the agent's, or `person`, the person's.",
                });
                OBSERVE
            }
            Some("act") => ACT,
            Some("status") => STATUS,
            Some(_) | None => continue,
        };
        if let Value::String(said) = &mut tool["description"] {
            said.push_str(more);
        }
    }
    list
}
