//! What `offhand run --json-lines` prints: one JSON object on each line, as
//! the run goes, for a program that follows it. Each is the envelope that
//! `--json` prints for a whole command, and its `data` holds the `event` it
//! is:
//!
//! - `start`, before the first step: `mode`, `desktop` and `task`.
//! - `step`, once what became of a reply is known: its number from 1 as
//!   `step`, and what `--json` holds of it in `steps`.
//! - `task`, when the person typed a new `task` in place of the one before.
//! - `end`, last: `state` and `message`, as `--json` holds them in `end`,
//!   and how many `steps` it took. With them, as there, what the run cost in
//!   tokens, when the model's service named that: `input_tokens`,
//!   `output_tokens` and `counted_steps`.
//!
//! The `ok` of the last line is true exactly when the command ends with 0,
//! as with `--json`. A line before it only says what happened, and is `ok`.
//!
//! A run that cannot start prints its error alone, on one line.

use offhand_core::brain::Step;
use offhand_core::desktop::Desktop;
use offhand_core::modes::Mode;
use offhand_core::output;
use serde_json::{Value, json};

use super::Outcome;
use super::print::step_json;

/// `data` in its envelope, on a line of its own: JSON escapes every line
/// break in a text.
fn line(data: Value) -> String {
    format!("{}\n", output::success("run", data))
}

pub fn start(mode: Mode, desktop: Desktop, task: &str) -> String {
    line(json!({
        "event": "start",
        "mode": mode.as_str(),
        "desktop": desktop.as_str(),
        "task": task,
    }))
}

pub fn new_task(task: &str) -> String {
    line(json!({ "event": "task", "task": task }))
}

/// Step `number` of a run, counted from 1.
pub fn step(number: usize, step: &Step) -> String {
    let mut data = step_json(step);
    data["event"] = "step".into();
    data["step"] = number.into();
    line(data)
}

/// The `data` of the last line, which its caller prints.
pub fn end(outcome: &Outcome) -> Value {
    let mut data = outcome.to_json()["end"].take();
    data["event"] = "end".into();
    data["steps"] = outcome.steps.len().into();
    data
}
