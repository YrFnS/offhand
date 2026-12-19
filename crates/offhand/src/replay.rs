//! `offhand replay`: prints how long each step of each run in a timing log
//! took (see `step_log`). It reads that one file, and no config, no screen
//! and no window, and acts on nothing. A line that is not a record of the
//! log is refused with `invalid_args`, which names the line, and nothing
//! is printed of the file.

use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use offhand_core::error::{Error, ErrorCode};
use serde_json::{Value, json};

use crate::args::ReplayArgs;
use crate::step_log::read::{self, EndRecord, Kind, Start, StepRecord};

/// The text and the JSON of the runs in `args.file`, oldest first.
pub fn run(args: &ReplayArgs) -> Result<(String, Value), Error> {
    let runs = runs(&args.file)?;
    let mut text = String::new();
    if runs.is_empty() {
        text.push_str("the log holds no run\n");
    }
    for run in &runs {
        run.write(&mut text);
    }
    let data: Vec<Value> = runs.iter().map(Run::to_json).collect();
    Ok((text, json!({ "runs": data })))
}

/// The records of one run, in the order the file holds them. A second
/// start or end of one run takes the place of the first.
#[derive(Default)]
struct Run {
    run: String,
    start: Option<Start>,
    steps: Vec<StepRecord>,
    end: Option<EndRecord>,
}

/// Reads `file` into its runs, in the order each first appears. A blank
/// line is passed over.
fn runs(file: &Path) -> Result<Vec<Run>, Error> {
    let text = fs::read_to_string(file).map_err(|error| {
        let file = file.display();
        Error::new(
            ErrorCode::Io,
            format!("reading the timing log {file}: {error}"),
        )
    })?;
    let mut runs: Vec<Run> = Vec::new();
    for (index, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let record = read::parse(line).map_err(|why| {
            let (number, file) = (index + 1, file.display());
            Error::new(
                ErrorCode::InvalidArgs,
                format!("line {number} of {file} is not a record of a timing log: {why}"),
            )
        })?;
        let at = runs.iter().position(|run| run.run == record.run);
        let run = match at {
            Some(at) => &mut runs[at],
            None => {
                runs.push(Run {
                    run: record.run,
                    ..Run::default()
                });
                runs.last_mut().expect("a run was just pushed")
            }
        };
        match record.kind {
            Kind::Start(start) => run.start = Some(start),
            Kind::Step(step) => run.steps.push(step),
            Kind::End(end) => run.end = Some(end),
        }
    }
    Ok(runs)
}

/// A time in microseconds as milliseconds, or `none` for a part that did
/// not happen.
fn millis(micros: Option<u64>) -> String {
    micros.map_or_else(
        || "none".to_owned(),
        |micros| format!("{}.{:03} ms", micros / 1000, micros % 1000),
    )
}

/// What became of a step's reply, on one line.
fn step_text(step: &StepRecord) -> String {
    let mut what = step.took.to_owned();
    if !step.commands.is_empty() {
        what.push(' ');
        what.push_str(&step.commands.join(" "));
    }
    let facts = [
        ("ran", step.ran.map(|ran| ran.to_string())),
        ("stopped", step.stopped.map(str::to_owned)),
        ("screen", step.screen.map(str::to_owned)),
        ("check", step.check.map(str::to_owned)),
    ];
    for (word, value) in facts {
        if let Some(value) = value {
            let _ = write!(what, ", {word} {value}");
        }
    }
    let times = &step.times;
    format!(
        "  step {}, {what}: observe {}, transport {}, inference {}, dispatch {}, response {}",
        step.step,
        millis(Some(times.observe)),
        millis(times.transport),
        millis(Some(times.inference)),
        millis(times.dispatch),
        millis(times.response),
    )
}

fn step_json(step: &StepRecord) -> Value {
    let times = &step.times;
    json!({
        "step": step.step,
        "took": step.took,
        "commands": step.commands,
        "ran": step.ran,
        "stopped": step.stopped,
        "screen": step.screen,
        "check": step.check,
        "observe_us": times.observe,
        "transport_us": times.transport,
        "inference_us": times.inference,
        "dispatch_us": times.dispatch,
        "response_us": times.response,
    })
}

impl Run {
    /// A line for how the run was made, one for each step, and one for how
    /// it ended.
    fn write(&self, text: &mut String) {
        // Writing to a String cannot fail.
        let _ = match &self.start {
            Some(start) => writeln!(
                text,
                "run {}: {} on {}, model {}",
                self.run,
                start.mode.as_str(),
                start.desktop.named(),
                start.model
            ),
            None => writeln!(text, "run {}: no start record", self.run),
        };
        for step in &self.steps {
            let _ = writeln!(text, "{}", step_text(step));
        }
        let _ = match &self.end {
            Some(end) => writeln!(
                text,
                "  end {} after {} steps, last look {}",
                end.state,
                end.steps,
                millis(end.last_look)
            ),
            None => writeln!(text, "  no end record"),
        };
    }

    fn to_json(&self) -> Value {
        let start = self.start.as_ref();
        let end = self.end.as_ref().map(
            |end| json!({ "state": end.state, "steps": end.steps, "last_look_us": end.last_look }),
        );
        json!({
            "run": self.run,
            "mode": start.map(|start| start.mode.as_str()),
            "desktop": start.map(|start| start.desktop.as_str()),
            "model": start.map(|start| start.model),
            "steps": self.steps.iter().map(step_json).collect::<Vec<_>>(),
            "end": end,
        })
    }
}
