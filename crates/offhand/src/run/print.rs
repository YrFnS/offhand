//! What `offhand run` prints: each step as text a person can follow, or
//! the whole run as JSON.

use std::fmt::Write as _;

use offhand_core::brain::{Check, End, ModelError, Step, Tokens, Took};
use offhand_core::desktop::Desktop;
use offhand_core::error::Error;
use offhand_core::modes::Mode;
use offhand_core::session::BatchResult;
use offhand_core::text::{printable, quote, shorten, visible};
use serde_json::{Value, json};

use super::Outcome;
use crate::act::{lines, screen_json, screen_line};
use crate::act_text::{add_asides, add_ways, asides, ways_line};

/// The most characters of a reply, of the task, or of any other text from
/// the model or the screen, that one line of the text shows. `--json`
/// holds the whole text.
// Fixed: it keeps one step to one line of a terminal or two, and nothing is
// lost by it, since `--json` holds the rest.
const SAID_CHARS: usize = 200;

/// Text from the model or the screen, as a line of the text shows it: cut
/// to `SAID_CHARS`, with every character that could end the line, reorder
/// it or hide in it written as its escape, as in what the model said.
fn shown(text: &str) -> String {
    visible(&shorten(text, SAID_CHARS))
}

/// The first lines of the text: the mode, the desktop and the task, and
/// the sentence of a run that is not on the desktop asked for.
pub fn head(mode: Mode, desktop: Desktop, aside: Option<&str>, task: &str) -> String {
    let (mode, desktop) = (mode.as_str(), desktop.named());
    let task = quote(task, SAID_CHARS);
    let mut text = format!("{mode} on {desktop}: task {task}\n");
    if let Some(aside) = aside {
        text.push_str(aside);
        text.push('\n');
    }
    text
}

/// What follows the head while the person can type.
pub const MAY_TYPE: &str = "to change the task, type a new one and press Enter\n";

/// The line that says the person gave a new task.
pub fn new_task(task: &str) -> String {
    format!("new task: {}\n", quote(task, SAID_CHARS))
}

/// Step `number` of a run in `mode`, counted from 1: what the model said,
/// on one line, then what became of it.
pub fn step_text(mode: Mode, number: usize, step: &Step) -> String {
    let said = quote(&step.said, SAID_CHARS);
    let shown = if step.pictured {
        "was shown a picture of the window and "
    } else {
        ""
    };
    let mut text = if step.plain {
        format!("step {number}: a plain command, no model was asked: {said}\n")
    } else {
        format!("step {number}: the model {shown}said {said}\n")
    };
    took(mode, &mut text, &step.took);
    text
}

fn took(mode: Mode, text: &mut String, took: &Took) {
    // Writing to a String cannot fail.
    let _ = match took {
        Took::Nothing(why) => writeln!(text, "  nothing ran: {}", shown(why)),
        Took::Lines { lines, answer } => {
            for line in lines {
                let _ = writeln!(text, "  {}", shown(&line.to_string()));
            }
            match answer {
                Ok(result) => answered(mode, text, result),
                Err(error) => writeln!(text, "  no line ran: {}", said(error)),
            }
        }
        Took::Done { reason, check } => writeln!(
            text,
            "  done: {}\n  {}",
            shown(reason),
            match check {
                Check::Same => "the window read the same on a fresh look",
                Check::Ticking => {
                    "the window read the same on a fresh look, but for the texts that keep \
                     changing, which the model had been told of (run.changing_texts)"
                }
                Check::Changed => {
                    "the window read otherwise on a fresh look, so the task goes on"
                }
                Check::Unread => {
                    "the window could not be read, so `done` is not taken and the task goes on"
                }
            }
        ),
        Took::Fail(reason) => writeln!(text, "  fail: {}", shown(reason)),
    };
}

/// What a batch answered, as `offhand act` says it.
fn answered(mode: Mode, text: &mut String, result: &BatchResult) -> std::fmt::Result {
    match mode {
        Mode::DryRun => writeln!(
            text,
            "  {} passed every check; nothing was done",
            lines(result.done)
        )?,
        Mode::Guide | Mode::Background | Mode::Auto | Mode::Drive => {
            writeln!(text, "  ran {}", lines(result.done))?;
        }
    }
    if let Some(stop) = &result.stopped {
        let (line, dropped) = (stop.line, lines(result.dropped));
        let stopped = said(&stop.error);
        writeln!(text, "  line {line} stopped the batch: {stopped}")?;
        writeln!(text, "  dropped {dropped}")?;
    }
    let after = [
        ways_line(result),
        screen_line(&result.screen),
        asides(result),
    ];
    for line in after.iter().flatten().flat_map(|said| said.lines()) {
        writeln!(text, "  {}", shown(line))?;
    }
    Ok(())
}

impl Outcome {
    /// Whether the task was done, which ends the command with 0.
    pub const fn done(&self) -> bool {
        match &self.end {
            End::Done(_) => true,
            End::Failed(_)
            | End::Steps
            | End::Time
            | End::NoProgress
            | End::NoCommand
            | End::NeedsConfirm(_)
            | End::Stopped
            | End::Paused
            | End::Model(_) => false,
        }
    }

    /// The mode and the desktop, then each step: what the model said, on
    /// one line, the lines of its reply, and what they answered. The last
    /// line says how the task ended. What the model said, and what a line
    /// answered, can repeat text from the screen. A run that prints as it
    /// goes prints the same text: `head`, then each `step` as it is known,
    /// then `end_text`.
    pub fn to_text(&self) -> String {
        let mut text = head(self.mode, self.desktop, self.aside, &self.task);
        let given = |by: usize| {
            let then = self.new_tasks.iter().filter(move |(after, _)| *after == by);
            then.map(|(_, task)| new_task(task)).collect::<String>()
        };
        text.push_str(&given(0));
        for (index, step) in self.steps.iter().enumerate() {
            text.push_str(&step_text(self.mode, index + 1, step));
            text.push_str(&given(index + 1));
        }
        text.push_str(&self.end_text());
        text
    }

    /// The end of the text: a line for what the run cost in tokens, when a
    /// step was counted, and the last line, which says how the task ended.
    /// That one stays last: a program that starts a run reads it there.
    pub fn end_text(&self) -> String {
        let (_, ended) = self.ended(shown);
        let cost = self.tokens().map_or_else(String::new, |(tokens, counted)| {
            // The sum of some steps must not read as that of all.
            let of = match self.steps.len() {
                steps if steps == counted => String::new(),
                steps => format!(", in {counted} of {steps} steps"),
            };
            let (input, output) = (tokens.input, tokens.output);
            format!("tokens, as the model's service counted them{of}: {input} in, {output} out\n")
        });
        format!("{cost}{ended}\n")
    }

    /// What the steps cost together whose replies named their tokens, and how
    /// many steps those are. None when no step did: absent, never zero.
    fn tokens(&self) -> Option<(Tokens, usize)> {
        let counted = self.steps.iter().filter_map(|step| step.timing.tokens);
        let steps = counted.clone().count();
        counted.reduce(Tokens::and).map(|tokens| (tokens, steps))
    }

    /// How the task ended: a word for `--json`, and a sentence, which puts
    /// the text of the model or the screen it repeats through `show`.
    fn ended(&self, show: fn(&str) -> String) -> (&'static str, String) {
        let steps = match self.steps.len() {
            1 => "1 step".to_owned(),
            steps => format!("{steps} steps"),
        };
        let bounds = &self.bounds;
        match &self.end {
            End::Done(reason) => ("done", format!("done in {steps}: {}", show(reason))),
            End::Failed(reason) => (
                "failed",
                format!(
                    "not done: the model says the task cannot be done: {}",
                    show(reason)
                ),
            ),
            End::Steps => (
                "max_steps",
                format!(
                    "stopped: the task took the {} replies run.max_steps allows and was not \
                     done by then",
                    bounds.max_steps
                ),
            ),
            End::Time => (
                "max_time",
                format!(
                    "stopped: the task took the {} ms run.max_millis allows and was not done by \
                     then",
                    bounds.max_millis
                ),
            ),
            End::NoProgress => (
                "no_progress",
                format!(
                    "stopped: {} turns in a row left the window reading the same, and ran no \
                     line or only lines sent before (run.no_progress_turns)",
                    bounds.no_progress_turns
                ),
            ),
            End::NoCommand => (
                "no_command",
                format!(
                    "stopped: the model was asked again {} times in a row (run.ask_again) and \
                     its reply still was not command lines alone",
                    bounds.ask_again
                ),
            ),
            End::NeedsConfirm(asked) => (
                "needs_confirm",
                format!(
                    "stopped: a line waits for a yes from the person at the machine and did \
                     not get it, and a run does not ask twice: {}",
                    show(asked)
                ),
            ),
            End::Stopped => (
                "stopped",
                "stopped by the person, with the stop key or `offhand stop`".to_owned(),
            ),
            End::Paused => (
                "paused",
                "stopped: the person's own mouse or keyboard paused the session, or input \
                 another program posted, or that neither could be watched, and the run ends there as a batch does; a new run \
                 starts unpaused"
                    .to_owned(),
            ),
            End::Model(ModelError::Final(why)) => (
                "model",
                format!("stopped: the model gave no reply: {}", show(why)),
            ),
            End::Model(ModelError::Transient(why)) => (
                "model",
                format!(
                    "stopped: the model gave no reply, and may give one when asked later: {}",
                    show(why)
                ),
            ),
        }
    }

    /// `mode`, `desktop` and `task`; `steps`, each with `said`, `plain`
    /// when it is the line of a plain command and no model was asked, `pictured`
    /// when a picture of the window went to the model with the turn, the kind
    /// of reply as `took`, and what belongs to that kind (a `done` has
    /// `agreed`, and `look`: `same`, `ticking` when only texts that keep
    /// changing did, `changed`, or `unread` when a look could not read the
    /// window); `new_tasks` when the person typed some, each with its `task`
    /// and the number of the step it came `after_step`; and `end`, with
    /// a `state` that is stable and a `message` for a person. When the
    /// model's service named what a reply cost, `end` holds the sum too, as
    /// `input_tokens` and `output_tokens`, and of how many steps it is, as
    /// `counted_steps`.
    pub fn to_json(&self) -> Value {
        let steps: Vec<Value> = self.steps.iter().map(step_json).collect();
        // The JSON keeps the whole text, on one line.
        let (state, message) = self.ended(printable);
        let mut data = json!({
            "mode": self.mode.as_str(),
            "desktop": self.desktop.as_str(),
            "task": self.task,
            "steps": steps,
            "end": { "state": state, "message": message },
        });
        if let Some((tokens, counted)) = self.tokens() {
            data["end"]["input_tokens"] = tokens.input.into();
            data["end"]["output_tokens"] = tokens.output.into();
            data["end"]["counted_steps"] = counted.into();
        }
        if !self.new_tasks.is_empty() {
            let one =
                |(after, task): &(usize, String)| json!({ "after_step": after, "task": task });
            data["new_tasks"] = self.new_tasks.iter().map(one).collect();
        }
        data
    }
}

/// An error on one line: its code, then its message, which can repeat text
/// from the screen.
fn said(error: &Error) -> String {
    format!("{}: {}", error.code.as_str(), shown(&error.message))
}

fn error_json(error: &Error) -> Value {
    json!({ "code": error.code.as_str(), "message": error.message })
}

pub(super) fn step_json(step: &Step) -> Value {
    let mut data = match &step.took {
        Took::Nothing(why) => json!({ "took": "nothing", "why": why }),
        Took::Lines { lines, answer } => {
            let lines: Vec<String> = lines.iter().map(ToString::to_string).collect();
            match answer {
                Ok(result) => {
                    let stopped = result.stopped.as_ref().map(|stop| {
                        let mut stopped = error_json(&stop.error);
                        stopped["line"] = stop.line.into();
                        stopped
                    });
                    let mut data = json!({
                        "took": "lines",
                        "lines": lines,
                        "done": result.done,
                        "stopped": stopped,
                        "dropped": result.dropped,
                        "screen": screen_json(&result.screen),
                    });
                    add_ways(&mut data, result);
                    add_asides(&mut data, result);
                    data
                }
                Err(error) => {
                    json!({ "took": "lines", "lines": lines, "error": error_json(error) })
                }
            }
        }
        Took::Done { reason, check } => {
            let look = match check {
                Check::Same => "same",
                Check::Ticking => "ticking",
                Check::Changed => "changed",
                Check::Unread => "unread",
            };
            let agreed = matches!(check, Check::Same | Check::Ticking);
            json!({ "took": "done", "reason": reason, "agreed": agreed, "look": look })
        }
        Took::Fail(reason) => json!({ "took": "fail", "reason": reason }),
    };
    data["said"] = step.said.as_str().into();
    if step.plain {
        data["plain"] = true.into();
    }
    if step.pictured {
        data["pictured"] = true.into();
    }
    data
}
