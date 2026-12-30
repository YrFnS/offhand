//! `offhand replay`: prints how long each step of each run in a timing log
//! took, and the tokens of a step that was counted (see `step_log`). It reads that one file, and no config, no screen
//! and no window, and acts on nothing. A line that is not a record of the
//! log is refused with `invalid_args`, which names the line, and nothing
//! is printed of the file. The file is read a line at a time and only the
//! form that was asked for is built, so what a log costs to replay is
//! near its own size: a log is never rotated, and one of a million steps
//! is no reason to run out of memory.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Read};
use std::path::Path;

use offhand_core::error::{Error, ErrorCode};
use serde_json::{Value, json};

use crate::args::ReplayArgs;
use crate::step_log::add_real_input;
use crate::step_log::read::{self, EndRecord, Kind, Start, StepRecord};

/// The most bytes one line of a log may hold. A record `step_log` writes
/// is a few hundred; a file that is no log, such as one with no line
/// break at all, is refused at this many and not read to its end.
const LINE_BYTES: usize = 1 << 20;

/// The runs in `args.file`, oldest first: as JSON under `--json`, with no
/// text, and as text otherwise, with no JSON.
pub fn run(args: &ReplayArgs) -> Result<(String, Value), Error> {
    let runs = runs(&args.file)?;
    if args.json {
        // shortcut: the JSON is still built whole before it is printed,
        // about twenty times the log's size in memory; write it as a
        // stream when a log too large for that must be read as JSON.
        let data: Vec<Value> = runs.iter().map(Run::to_json).collect();
        return Ok((String::new(), json!({ "runs": data })));
    }
    let mut text = String::new();
    if runs.is_empty() {
        text.push_str("the log holds no run\n");
    }
    for run in &runs {
        run.write(&mut text);
    }
    Ok((text, Value::Null))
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
    let failed = |error: io::Error| {
        let file = file.display();
        Error::new(
            ErrorCode::Io,
            format!("reading the timing log {file}: {error}"),
        )
    };
    let mut reader = BufReader::new(File::open(file).map_err(failed)?);
    let mut runs: Vec<Run> = Vec::new();
    // Where each run is in `runs`: a search of them for every line would
    // take a log of many runs minutes.
    let mut places: HashMap<String, usize> = HashMap::new();
    let mut line = Vec::new();
    for number in 1_usize.. {
        line.clear();
        // One byte past the most, which tells a longer line from a line of
        // just that many.
        let most = u64::try_from(LINE_BYTES).map_or(u64::MAX, |most| most.saturating_add(1));
        let read = reader.by_ref().take(most).read_until(b'\n', &mut line);
        if read.map_err(failed)? == 0 {
            break;
        }
        let refused = |why: String| {
            let file = file.display();
            Error::new(
                ErrorCode::InvalidArgs,
                format!("line {number} of {file} is not a record of a timing log: {why}"),
            )
        };
        if line.len() > LINE_BYTES {
            return Err(refused(format!("it is longer than {LINE_BYTES} bytes")));
        }
        let text =
            str::from_utf8(&line).map_err(|error| refused(format!("it is not text: {error}")))?;
        if text.trim().is_empty() {
            continue;
        }
        let record = read::parse(text).map_err(refused)?;
        let at = match places.get(&record.run) {
            Some(&at) => at,
            None => {
                places.insert(record.run.clone(), runs.len());
                runs.push(Run {
                    run: record.run,
                    ..Run::default()
                });
                runs.len() - 1
            }
        };
        let run = &mut runs[at];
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
    // Only a step that was counted says so.
    let tokens = step.tokens.map_or_else(String::new, |tokens| {
        format!(", tokens {} in {} out", tokens.input, tokens.output)
    });
    format!(
        "  step {}, {what}: observe {}, transport {}, inference {}, dispatch {}, response {}{tokens}",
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
    let mut data = json!({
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
    });
    if let Some(tokens) = step.tokens {
        data["input_tokens"] = tokens.input.into();
        data["output_tokens"] = tokens.output.into();
    }
    data
}

impl Run {
    /// A line for how the run was made, one for each step, and one for how
    /// it ended.
    fn write(&self, text: &mut String) {
        // Writing to a String cannot fail.
        let _ = match &self.start {
            Some(start) => writeln!(
                text,
                "run {}: {} on {}, model {}{}",
                self.run,
                start.mode.as_str(),
                start.desktop.named(),
                start.model,
                real_input(start.real_input)
            ),
            None => writeln!(text, "run {}: no start record", self.run),
        };
        for step in &self.steps {
            let _ = writeln!(text, "{}", step_text(step));
        }
        let _ = match &self.end {
            Some(end) => writeln!(
                text,
                "  end {} after {} steps, last look {}{}",
                end.state,
                end.steps,
                millis(end.last_look),
                real_input(end.real_input)
            ),
            None => writeln!(text, "  no end record"),
        };
    }

    fn to_json(&self) -> Value {
        let start = self.start.as_ref();
        let end = self.end.as_ref().map(|end| {
            let mut data = json!({
                "state": end.state,
                "steps": end.steps,
                "last_look_us": end.last_look,
            });
            add_real_input(&mut data, end.real_input);
            data
        });
        let mut data = json!({
            "run": self.run,
            "mode": start.map(|start| start.mode.as_str()),
            "desktop": start.map(|start| start.desktop.as_str()),
            "model": start.map(|start| start.model),
            "steps": self.steps.iter().map(step_json).collect::<Vec<_>>(),
            "end": end,
        });
        add_real_input(&mut data, start.and_then(|start| start.real_input));
        data
    }
}

/// Whether an auto run might use real input, after the rest of its line.
fn real_input(word: Option<&str>) -> String {
    word.map_or_else(String::new, |word| format!(", real input {word}"))
}
