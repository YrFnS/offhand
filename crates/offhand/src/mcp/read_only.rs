//! `offhand mcp --read-only`: a server that offers only the tools that
//! change nothing. `tools/list` leaves the others out, and `tools/call`
//! answers one of them as it answers a name no tool has. The holder of such
//! a server keeps a dry-run session, so a call that got past both would
//! still post no input, perform no accessibility action and open nothing.

use serde_json::Value;

/// The tools a read-only server offers. `observe` reads one window and
/// `status` reads no screen; neither changes anything on the machine.
const TOOLS: [&str; 2] = ["observe", "status"];

/// What a read-only server adds to the mode line of `status` and to its
/// answer for a tool it does not offer.
const NOTE: &str = "; this server is read-only and offers only observe and status";

/// Whether a server offers the tool `name`.
pub fn offers(read_only: bool, name: &str) -> bool {
    !read_only || TOOLS.contains(&name)
}

/// `list`, the answer to `tools/list` of a server that offers every tool,
/// cut down to what a read-only server offers. What it says of a tool it
/// keeps stays as it was.
pub fn only(mut list: Value) -> Value {
    if let Some(tools) = list.get_mut("tools").and_then(Value::as_array_mut) {
        tools.retain(|tool| tool["name"].as_str().is_some_and(|name| offers(true, name)));
    }
    list
}

/// `NOTE` for a read-only server, and nothing for any other.
pub const fn note(read_only: bool) -> &'static str {
    if read_only { NOTE } else { "" }
}
