//! `offhand bench`: how long the steps of looking at one window take.
//!
//! One run lists the windows, reads the window's snapshot, builds the text
//! `observe` prints from it, reads one element again by its handle (the
//! read that comes just before an action) and captures the window's
//! picture. It only looks: nothing is acted on, and no picture is kept.
//! With `--line` each run ends with that one line, which does act (see
//! `bench_line`).

use std::time::Duration;

use offhand_core::config::Config;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::{Filter, Snapshot};
use offhand_core::platform::{CaptureTarget, Platform};
use serde_json::{Value, json};

use crate::args::BenchArgs;
use crate::bench_line::Acting;
use crate::observe::{Advice, choose};
use crate::window_form;

const ADVICE: Advice = Advice {
    none: "; `offhand windows` lists the open windows",
    several: "; choose one with --window",
};

/// The steps of one run, in the order they are taken and printed.
const STEPS: [&str; 5] = ["windows", "snapshot", "text", "element", "capture"];

/// How large the last run found the window's snapshot.
struct Size {
    /// Every element of the snapshot.
    elements: usize,
    /// The elements the text holds, after the cap on a snapshot's size.
    printed: usize,
    /// The characters of the text.
    chars: usize,
    /// The id of the element that was read again.
    reread: u32,
}

/// Measures the window `args` choose `args.runs` times and returns the text
/// form and the JSON form of what it found. `clock` says how much time has
/// passed since a moment of its own choosing; a step took the difference
/// between its answers just before and just after.
pub fn run(
    args: &BenchArgs,
    config: &Config,
    platform: &mut dyn Platform,
    clock: &mut dyn FnMut() -> Duration,
) -> Result<(String, Value), Error> {
    let [
        mut windows,
        mut snapshot,
        mut text,
        mut element,
        mut capture,
    ] = STEPS.map(|_| Vec::new());
    let limits = &config.limits;
    let runs = args.runs.unwrap_or(config.bench.runs);
    let line = (args.line.as_deref()).map(Acting::parse).transpose()?;
    let (mut acting, mut acted) = (None, Vec::new());
    let mut measured = None;
    for _ in 0..runs {
        let listed = timed(clock, &mut windows, || platform.windows())?;
        // The first listing chooses the window, and every run measures it.
        let window = match measured {
            Some((window, _)) => window,
            None => choose(&args.pick, listed, &ADVICE)?,
        };
        let tree = timed(clock, &mut snapshot, || platform.snapshot(window.handle))?;
        let (read, printed, chars) = timed(clock, &mut text, || {
            let read = Snapshot::from_tree(tree);
            let view = read.view(&Filter::default(), limits)?;
            let (printed, chars) = (view.elements().len(), view.to_text().chars().count());
            Ok((read, printed, chars))
        })?;
        // The first element inside the window that an action could name,
        // as actions name controls, or the window itself when it has none.
        let mut inside = read.elements().iter().skip(1);
        let actionable = inside.find(|element| element.capabilities.any());
        let reread = actionable.map_or(1, |element| element.id);
        let handle = read
            .handle(reread)
            .expect("a snapshot has a handle for each of its ids, and its window is #1");
        timed(clock, &mut element, || platform.element(handle))?;
        let target = CaptureTarget::Window(window.handle);
        timed(clock, &mut capture, || platform.capture(target))?;
        if let Some(line) = &line {
            let acting = match &mut acting {
                Some(acting) => acting,
                None => acting.insert(Acting::on(line, &window, config)?),
            };
            acting.look(platform)?;
            timed(clock, &mut acted, || acting.act(platform))?;
        }
        let size = Size {
            elements: read.elements().len(),
            printed,
            chars,
            reread,
        };
        measured = Some((window, size));
    }
    let Some((window, size)) = measured else {
        return Err(Error::new(
            ErrorCode::InvalidArgs,
            "bench needs one run at least",
        ));
    };

    let chars = limits.snapshot_text_chars;
    let mut table = format!(
        "window {}\nsnapshot {} elements, {} printed, {} characters\nelement #{} read again\n{} runs, in milliseconds\n{:<9}{:>11}{:>11}{:>11}\n",
        window_form::text(&window, chars),
        size.elements,
        size.printed,
        size.chars,
        size.reread,
        runs,
        "",
        "fastest",
        "median",
        "slowest",
    );
    let mut millis = serde_json::Map::new();
    let looked = STEPS
        .into_iter()
        .zip([windows, snapshot, text, element, capture]);
    let acted = (!acted.is_empty()).then_some(("line", acted));
    for (step, samples) in looked.chain(acted) {
        let [fastest, median, slowest] = spread(samples).map(to_millis);
        table.push_str(&format!(
            "{step:<9}{fastest:>11.3}{median:>11.3}{slowest:>11.3}\n"
        ));
        millis.insert(
            step.to_owned(),
            json!({ "fastest": fastest, "median": median, "slowest": slowest }),
        );
    }
    let mut data = json!({
        "window": window_form::json(&window, chars),
        "runs": runs,
        "snapshot": {
            "elements": size.elements,
            "printed": size.printed,
            "chars": size.chars,
        },
        "reread": size.reread,
        "millis": millis,
    });
    if let Some(line) = line {
        data["line"] = line.to_string().into();
    }
    Ok((table, data))
}

/// Does `work` and adds how long it took to `samples`. Work that fails is
/// not a sample.
fn timed<T>(
    clock: &mut dyn FnMut() -> Duration,
    samples: &mut Vec<Duration>,
    work: impl FnOnce() -> Result<T, Error>,
) -> Result<T, Error> {
    let before = clock();
    let done = work()?;
    samples.push(clock().saturating_sub(before));
    Ok(done)
}

/// The fastest, the median and the slowest of `samples`, of which there is
/// one at least. With an even number of them, the median is halfway between
/// the two in the middle.
pub fn spread(mut samples: Vec<Duration>) -> [Duration; 3] {
    samples.sort();
    let middle = samples.len() / 2;
    let median = if samples.len().is_multiple_of(2) {
        (samples[middle - 1] + samples[middle]) / 2
    } else {
        samples[middle]
    };
    [samples[0], median, samples[samples.len() - 1]]
}

/// A time in milliseconds, to the microsecond.
fn to_millis(time: Duration) -> f64 {
    (time.as_secs_f64() * 1_000_000.0).round() / 1000.0
}
