//! The harness's program, started ahead of its turn (`harness.standby`),
//! for Claude Code, the one harness whose program can wait for a turn.
//!
//! Claude Code takes about as long to start and to end as its model takes
//! to answer a turn: of a reply that took 2 s, its version 2.1.353 spent a
//! quarter of a second starting and three quarters ending. So the program
//! for the next reply is started when this one is asked: it starts while
//! this reply is awaited and its lines run, and waits, silent, for its
//! turn. And a program is ended as soon as it has printed the line that
//! closes its turn. A run starts one program more than it has replies,
//! and the one left over is ended unasked.
//!
//! Each program still answers one turn and ends, so the model is shown
//! what the loop shows it and nothing of an earlier turn. It is started as
//! `harness` starts every program: no shell, the whole path, none of the
//! harness's tools, servers or settings, and the rules as an argument. As
//! the rules are an argument, a program started ahead with other rules
//! than its turn has is ended, and one is started for the turn.
//!
//! What differs is the format, since a program that reads plain text gives
//! up on a standard input that stays silent: the turn is written to it as
//! one line of JSON, and of the lines of JSON it prints, the one that
//! closes the turn holds the reply.

use std::path::Path;
use std::process::Command;
use std::time::Duration;

use offhand_core::brain::ModelError;
use serde_json::{Value, json};

use super::claude::command_as;
use super::harness::Started;

/// What tells Claude Code 2.1.353 to read its turn as a line of JSON and
/// to print lines of JSON, which it prints only with `--verbose`.
const FORMAT: [&str; 5] = [
    "--input-format",
    "stream-json",
    "--output-format",
    "stream-json",
    "--verbose",
];

/// Claude Code as `claude::command` starts it, but for the format: it
/// waits for one turn on its standard input for as long as that is open.
pub(super) fn claude(program: &Path, model: &str, rules: &str) -> Command {
    command_as(program, &FORMAT, model, rules)
}

/// The programs of a run that starts each ahead of its turn.
#[derive(Debug, Default)]
pub(super) struct Standby {
    /// The program started for the next turn, and the rules it was given.
    /// It is ended when this is let go (see `Started`).
    ahead: Option<(String, Started)>,
}

impl Standby {
    /// The reply to `said` of a program `start` makes, which was given
    /// `rules`: the one started ahead when it was given the same rules,
    /// and else one started now. The program for the next turn is started
    /// before this one is asked. `wait` and `stopped` are those of
    /// `Started::ask`, and no program is kept after a reply that failed.
    pub(super) fn reply(
        &mut self,
        start: &dyn Fn() -> Command,
        rules: &str,
        said: &str,
        wait: Duration,
        stopped: &mut dyn FnMut() -> bool,
    ) -> Result<String, ModelError> {
        let ahead = self.ahead.take().filter(|(given, _)| given == rules);
        let asked = match ahead {
            Some((_, started)) => started,
            None => Started::new(start())?,
        };
        // One that does not start says so when its own turn comes.
        let next = Started::new(start()).ok();
        self.ahead = next.map(|next| (rules.to_owned(), next));
        let whole = |line: &[u8]| closing(line).is_some();
        let printed = asked.ask(&line(said), whole, wait, stopped);
        let reply = printed.and_then(|printed| reply_of(&printed));
        if reply.is_err() {
            // The run ends here, now with the person's stop, or the model is
            // asked again after a pause (`run.retries`), with a new program.
            self.ahead = None;
        }
        reply
    }
}

/// `said` as the one line a program started by `claude` reads its turn
/// from.
pub(super) fn line(said: &str) -> String {
    let content = json!([{ "type": "text", "text": said }]);
    let turn = json!({ "type": "user", "message": { "role": "user", "content": content } });
    format!("{turn}\n")
}

/// What `line` holds when it is the line a program started by `claude`
/// closes its turn with: JSON of the type `result`.
pub(super) fn closing(line: &[u8]) -> Option<Value> {
    let line = serde_json::from_slice::<Value>(line).ok();
    line.filter(|line| line["type"] == "result")
}

/// The reply in what a program started by `claude` printed: the text of
/// the line that closes its turn, without the blank at either end. A line
/// that is not JSON is passed over, and so is every other line of JSON.
pub(super) fn reply_of(printed: &str) -> Result<String, ModelError> {
    let closing = printed.lines().find_map(|line| closing(line.as_bytes()));
    let none = || ModelError::Transient("the harness ended well and printed no reply".to_owned());
    let closing = closing.ok_or_else(none)?;
    if closing["is_error"] != false || closing["subtype"] != "success" {
        return Err(ModelError::Final(
            "the harness answered with an error, and what it printed was not taken for a reply. \
             offhand reads none of what it says of its errors: run the harness by hand to see \
             them"
                .to_owned(),
        ));
    }
    let reply = closing["result"].as_str().unwrap_or_default().trim();
    if reply.is_empty() {
        return Err(none());
    }
    Ok(reply.to_owned())
}
