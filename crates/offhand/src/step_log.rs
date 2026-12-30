//! The per-step timing log of `offhand run`: how long each step took, one
//! JSON object per line, appended to the file `timing.file` names while
//! `timing.log` is on. `offhand replay` reads it back (see `read`).
//!
//! A run writes three kinds of record, each with the `record` it is and the
//! `run` it belongs to, a mark made of the time the run started and its
//! process id, so the records of runs that share the file stay apart:
//!
//! - `start`: the `format` (1), the `mode`, the `desktop`, and the `model`,
//!   which is `script`, the name of the person's harness (`claude`,
//!   `codex`), or `openai-compatible`, `anthropic` or `vendor` for an endpoint: the word
//!   alone, nothing of its address.
//! - `step`: its number from 1; what became of the reply as `took`
//!   (`nothing`, `lines`, `done`, `fail`); the name of each command it
//!   sent, as `commands`; how many of them `ran`; the stable code of the
//!   error it `stopped` at; what the look after them saw of the window, as
//!   `screen`; what the look after a `done` found, as `check`; and the
//!   times, in microseconds: `observe_us`, `transport_us`,
//!   `inference_us`, `dispatch_us`, `response_us` (see `brain::Timing`).
//! - `end`: the `state` a run's `--json` ends with, how many `steps` it
//!   took, and `last_look_us`, the look no step used.
//!
//! In auto mode on the person's desktop, and nowhere else, `start` and
//! `end` hold `real_input` too: whether the run might use the person's
//! mouse and keyboard then, as `allowed`, `asked` or `refused`.
//!
//! A `step` each of whose replies named what it cost, and no other, holds
//! `input_tokens` and `output_tokens` too: the tokens the model was sent
//! and the tokens it wrote, as its service counted them (see
//! `brain::Tokens`). A step without them was not counted, which is not 0.
//!
//! A key whose part did not happen is null: absent, never zero. No record
//! holds a text of the screen, the model, the task or the lines: no name,
//! no value, no reason, no typed text. Only numbers, and words from the
//! fixed lists `read` takes.

use std::time::Duration;

use offhand_core::actions::Command;
use offhand_core::brain::{Check, End, Ended, ModelError, Step, Timing, Tokens, Took};
use offhand_core::config::HarnessName;
use offhand_core::desktop::Desktop;
use offhand_core::error::ErrorCode;
use offhand_core::modes::Mode;
use serde_json::{Value, json};

use crate::act::screen_json;

pub mod read;
#[cfg(test)]
mod read_tests;

/// The format the records are written in. A record of another is refused.
pub const FORMAT: u64 = 1;

/// The model of a run that reads its replies from a script.
pub const MODEL: &str = "script";

/// Every model a run can have: the script, or what the config file names
/// by the name it gives it, the person's harness or an endpoint.
pub const MODELS: [&str; 8] = [
    MODEL,
    // A task that needed none (`run.plain_commands`).
    HarnessName::None.word(),
    HarnessName::Claude.word(),
    HarnessName::Codex.word(),
    HarnessName::Opencode.word(),
    HarnessName::OpenaiCompatible.word(),
    HarnessName::Anthropic.word(),
    HarnessName::Vendor.word(),
];

/// The name of `command`, as its line starts with it: no target, no text.
pub fn command_name(command: &Command) -> &'static str {
    match command {
        Command::Named(named) => command_name(named.line()),
        Command::Click { .. } => "click",
        Command::Move { .. } => "move",
        Command::Drag { .. } => "drag",
        Command::Scroll { .. } => "scroll",
        Command::Type { .. } => "type",
        Command::Set { .. } => "set",
        Command::Key { .. } => "key",
        Command::Hold { .. } => "hold",
        Command::Release { .. } => "release",
        Command::Focus { .. } => "focus",
        Command::State { verb, .. } => verb.word(),
        Command::Window { .. } => "window",
        Command::Open { .. } => "open",
        Command::Close { .. } => "close",
        Command::Upload { .. } => "upload",
        Command::Clipboard { .. } => "clipboard",
        Command::Shape(shape) => shape.kind.word(),
        Command::Clear => "clear",
        Command::Wait { .. } | Command::WaitFor { .. } => "wait",
        Command::Confirm { .. } => "confirm",
    }
}

/// The state a run's `--json` ends with for `end`.
pub const fn state(end: &End) -> &'static str {
    match end {
        End::Done(_) => "done",
        End::Failed(_) => "failed",
        End::Steps => "max_steps",
        End::Time => "max_time",
        End::NoProgress => "no_progress",
        End::NoCommand => "no_command",
        End::NeedsConfirm(_) => "needs_confirm",
        End::Stopped => "stopped",
        End::Paused => "paused",
        End::Model(ModelError::Final(_) | ModelError::Transient(_)) => "model",
    }
}

/// A time in whole microseconds, as a record holds it.
pub fn micros(time: Duration) -> u64 {
    u64::try_from(time.as_micros()).unwrap_or(u64::MAX)
}

fn maybe(time: Option<Duration>) -> Value {
    time.map(micros).into()
}

/// The record a run of `run` starts with.
pub fn start(run: &str, mode: Mode, desktop: Desktop) -> Value {
    json!({
        "record": "start",
        "format": FORMAT,
        "run": run,
        "mode": mode.as_str(),
        "desktop": desktop.as_str(),
        "model": MODEL,
    })
}

/// Puts `word`, one of `RealInput::WORDS`, in the start or the end record
/// of an auto run, which alone has one.
pub fn add_real_input(record: &mut Value, word: Option<&'static str>) {
    if let Some(word) = word {
        record["real_input"] = word.into();
    }
}

/// The record of step `number` of `run`.
pub fn step(run: &str, number: usize, step: &Step) -> Value {
    let (mut commands, mut ran, mut stopped) = (Vec::new(), Value::Null, Value::Null);
    let (mut screen, mut check) = (Value::Null, Value::Null);
    let took = match &step.took {
        Took::Nothing(_) => "nothing",
        Took::Lines { lines, answer } => {
            commands = lines.iter().map(command_name).collect();
            match answer {
                Ok(result) => {
                    ran = result.done.into();
                    let error = result.stopped.as_ref().map(|stop| stop.error.code);
                    stopped = error.map(ErrorCode::as_str).into();
                    screen = screen_json(&result.screen)["state"].clone();
                }
                Err(error) => {
                    ran = 0.into();
                    stopped = error.code.as_str().into();
                }
            }
            "lines"
        }
        Took::Done { check: found, .. } => {
            check = match found {
                Check::Same => "same",
                Check::Ticking => "ticking",
                Check::Changed => "changed",
                Check::Unread => "unread",
            }
            .into();
            "done"
        }
        Took::Fail(_) => "fail",
    };
    let Timing {
        observe,
        transport,
        inference,
        dispatch,
        response,
        tokens,
    } = step.timing;
    let mut record = json!({
        "record": "step",
        "run": run,
        "step": number,
        "took": took,
        "commands": commands,
        "ran": ran,
        "stopped": stopped,
        "screen": screen,
        "check": check,
        "observe_us": micros(observe),
        "transport_us": maybe(transport),
        "inference_us": micros(inference),
        "dispatch_us": maybe(dispatch),
        "response_us": maybe(response),
    });
    if let Some(Tokens { input, output }) = tokens {
        record["input_tokens"] = input.into();
        record["output_tokens"] = output.into();
    }
    record
}

/// The record a run of `run` that took `steps` steps ends with.
pub fn end(run: &str, ended: &Ended, steps: usize) -> Value {
    json!({
        "record": "end",
        "run": run,
        "state": state(&ended.end),
        "steps": steps,
        "last_look_us": maybe(ended.last_look),
    })
}
