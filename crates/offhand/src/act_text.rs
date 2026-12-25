//! `offhand act --text`: the elements that hold a text once the lines have
//! run, so that a caller reads the answer in the same command. And how each
//! line of an auto batch ran, that a batch paused the session and what the
//! platform notes beside it, as every answer about one says it.

use offhand_core::config::Limits;
use offhand_core::error::Error;
use offhand_core::perception::Filter;
use offhand_core::platform::{Platform, WindowHandle};
use offhand_core::session::{BatchResult, Session, Way};
use offhand_core::text::printable;
use serde_json::{Value, json};

/// What is said of a window that came to rest after lines that acted, and
/// shows nothing new but that (`Settled::early`).
pub const EARLY: &str = "only the focus, a state or a place changed, so this may be early: \
                         `wait \"text\"` goes on once the window shows the text";

/// `behind: line 1; with real input: lines 2, 4`. None when no line of an
/// auto batch acted, and in every other mode.
pub fn ways_line(result: &BatchResult) -> Option<String> {
    let ran = |way: Way| {
        let lines: Vec<String> = (result.ways.iter())
            .filter(|(_, was)| *was == way)
            .map(|(line, _)| line.to_string())
            .collect();
        let noun = if lines.len() == 1 { "line" } else { "lines" };
        (!lines.is_empty()).then(|| format!("{}: {noun} {}", way.said(), lines.join(", ")))
    };
    let said: Vec<String> = Way::ALL.into_iter().filter_map(ran).collect();
    (!said.is_empty()).then(|| said.join("; "))
}

/// Puts the same in `data` as `ways`, each with its `line` and its `way`:
/// `behind`, `screen`, `real_input` or `real_input_begun`. Where `ways_line`
/// is None there is no such key.
pub fn add_ways(data: &mut Value, result: &BatchResult) {
    if !result.ways.is_empty() {
        let ways =
            (result.ways.iter()).map(|(line, way)| json!({ "line": line, "way": way.word() }));
        data["ways"] = ways.collect();
    }
}

/// `the session is now paused:` and why, after a batch that paused it where
/// no line's error says so, then each of the platform's notes, then what a
/// `clipboard` line read and what became of the clipboard, one to a line. None
/// when there is nothing to say.
pub fn asides(result: &BatchResult) -> Option<String> {
    let paused = result.pause_untold();
    let paused = paused.map(|why| format!("the session is now paused: {why}"));
    let notes = result.notes.iter().map(|note| printable(note));
    let clips = result.clips.lines();
    let clips = clips.iter().map(|line| printable(line));
    let said: Vec<String> = paused.into_iter().chain(notes).chain(clips).collect();
    (!said.is_empty()).then(|| said.join("\n"))
}

/// Puts `"paused": true` in `data` after a batch that paused the session,
/// also where a line's error says it, and `"notes"` after one with notes. In
/// `clipboard` is each text that was read, with its `line`, and in
/// `clipboard_lost` why the person's own could not be put back. No such key
/// where there is nothing to say.
pub fn add_asides(data: &mut Value, result: &BatchResult) {
    if result.paused.is_some() {
        data["paused"] = true.into();
    }
    if !result.notes.is_empty() {
        data["notes"] = (*result.notes).into();
    }
    if !result.clips.read.is_empty() {
        let read = result.clips.read.iter();
        let read = read.map(|(line, text)| json!({ "line": line, "text": text }));
        data["clipboard"] = read.collect();
    }
    if let Some(why) = &result.clips.lost {
        data["clipboard_lost"] = why.as_str().into();
    }
}

/// The elements of the session's window whose name or value contains
/// `text`, once the window has come to rest, as `offhand observe --text`
/// prints them: lines of text, and the same as JSON. With the handle
/// `marked` they come under the window's mark, which the next `--snapshot`
/// takes; a window of the agent's own desktop ends with the run and has
/// none. With no such element, and where the lines `acted`, it says so when
/// the window may have been read too early (`EARLY`, and `early` as JSON). A
/// window that cannot be read is said to be so, since the lines
/// before it ran.
pub fn held(
    session: &mut Session,
    platform: &mut dyn Platform,
    text: &str,
    (marked, acted): (Option<WindowHandle>, bool),
    limits: &Limits,
) -> (String, Value) {
    let read = read(session, platform, text, (marked, acted), limits);
    read.unwrap_or_else(|error| {
        let (code, message) = (error.code.as_str(), error.message);
        (
            format!("the window was not read: {code}: {}\n", printable(&message)),
            json!({ "error": { "code": code, "message": message } }),
        )
    })
}

fn read(
    session: &mut Session,
    platform: &mut dyn Platform,
    text: &str,
    (marked, acted): (Option<WindowHandle>, bool),
    limits: &Limits,
) -> Result<(String, Value), Error> {
    let filter = Filter {
        text: Some(text.to_owned()),
        ..Filter::default()
    };
    let settled = session.settle(platform)?;
    let (early, snapshot) = (acted && settled.early(), settled.snapshot);
    let view = snapshot.view(&filter, limits)?;
    let early = early && view.elements().is_empty();
    let mark = marked.map(|handle| snapshot.mark(handle, platform.made_by(handle)));
    let head = (mark.as_ref()).map(|mark| format!("snapshot {mark}\n"));
    let lines = match view.elements() {
        // What follows, if anything, says what the search did not see.
        [] => "no element holds the text\n".to_owned() + &view.to_text(),
        [_, ..] => view.to_text(),
    };
    let mut said = head.unwrap_or_default() + &lines;
    let mut data = json!({ "mark": mark, "snapshot": view.to_json() });
    if early {
        said = format!("{said}{EARLY}\n");
        data["early"] = true.into();
    }
    Ok((said, data))
}
