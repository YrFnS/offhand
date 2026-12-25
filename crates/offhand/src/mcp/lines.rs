//! What the tool `act` says of the lines that `tools` has no room to teach,
//! one entry for each. They stand in its description after the `window` lines.

/// `close "App"`.
const CLOSE: &str = "`close \"Character Map\"` closes the windows of an app, by the name they \
    are listed under, wherever `open` runs: unasked on the agent's own desktop, and for a copy \
    this session opened and then observed, with no newer window; for any other app the person is asked. Nothing is ended \
    by force: an app that first asks whether to save stays, and the line is `refused`. ";

/// All of them, for the description of `act`.
pub fn act() -> String {
    [CLOSE].concat()
}
