//! `offhand run` prints each step as it happens: the step's text is
//! written and flushed before the model is asked again, escaped and cut as
//! the whole text is, and the line that says how the run ended comes once,
//! after the last step.

use super::typed::Typed;
use std::cell::RefCell;
use std::io::{self, Write};
use std::rc::Rc;
use std::time::{Duration, Instant};

use offhand_core::brain::{Model, ModelError, Scripted, Turn};
use offhand_core::config::Config;
use offhand_core::platform::Platform;
use offhand_core::platform::fake::FakePlatform;

use super::config_tests::Temporary;
use super::print_tests::hidden_and_long;
use super::{Outcome, run_streamed, run_watched};
use crate::args::{Cli, RunArgs, parse};
use crate::test_desktop::{desktop, is_clean};

/// What happened, in the order it happened.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Event {
    /// The model was asked for a reply.
    Asked,
    /// This text was flushed to the output.
    Printed(String),
}

type Log = Rc<RefCell<Vec<Event>>>;

/// An output that notes each text when it is flushed, as a person
/// watching the terminal would first see it.
struct Watched {
    log: Log,
    unflushed: Vec<u8>,
}

impl Write for Watched {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.unflushed.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        let text = String::from_utf8(std::mem::take(&mut self.unflushed));
        let text = text.expect("the run prints UTF-8");
        self.log.borrow_mut().push(Event::Printed(text));
        Ok(())
    }
}

/// The script's model, noting each time it is asked.
struct Counted {
    model: Scripted,
    log: Log,
}

impl Model for Counted {
    fn reply(
        &mut self,
        turn: &Turn<'_>,
        stopped: &mut dyn FnMut() -> bool,
    ) -> Result<String, ModelError> {
        self.log.borrow_mut().push(Event::Asked);
        self.model.reply(turn, stopped)
    }
}

/// The arguments of a run with the config `config`, the replies of
/// `script` and `options`, and the files that hold them, which go when
/// the test ends. `name` keeps the files of two tests apart.
fn arguments(
    name: &str,
    config: &str,
    script: &str,
    options: &[&str],
) -> (RunArgs, [Temporary; 2]) {
    let config = Temporary::new(&format!("stream-{name}.toml"), config);
    let script = Temporary::new(&format!("stream-{name}.txt"), script);
    let (config_path, script_path) = (config.path(), script.path());
    let fixed = [
        "run",
        "open Ana's message",
        "--config",
        &config_path,
        "--script",
        &script_path,
    ];
    let line = fixed.into_iter().chain(options.iter().copied());
    let Ok(Cli::Run(args)) = parse(line.map(str::to_owned)) else {
        panic!("the arguments of run parse: {options:?}");
    };
    (args, [config, script])
}

/// Runs the task on `platform`, printing as it goes, and says what
/// happened in order.
fn stream(
    name: &str,
    script: &str,
    options: &[&str],
    platform: &mut FakePlatform,
) -> (Outcome, Vec<Event>) {
    let (args, _files) = arguments(name, "", script, options);
    let log = Log::default();
    let mut out = Watched {
        log: Rc::clone(&log),
        unflushed: Vec::new(),
    };
    let counted = |text: &str| Counted {
        model: Scripted::from_text(text),
        log: Rc::clone(&log),
    };
    let outcome = run_streamed(&args, Some(&mut out), counted, |_: &Config, _| {
        Ok(platform as &mut dyn Platform)
    });
    let outcome = outcome.expect("the run starts");
    assert!(out.unflushed.is_empty(), "every text was flushed");
    let events = log.borrow().clone();
    (outcome, events)
}

/// Every text that was printed, in order.
fn printed(events: &[Event]) -> Vec<&str> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::Printed(text) => Some(text.as_str()),
            Event::Asked => None,
        })
        .collect()
}

#[test]
fn each_step_prints_before_the_model_is_asked_again() {
    let mut platform = desktop();
    let script = "click #7\n---\nnope\n---\ndone \"the message is open\"\n";
    let (ran, events) = stream("order", script, &[], &mut platform);
    assert!(ran.done());
    let kinds: Vec<&str> = events
        .iter()
        .map(|event| match event {
            Event::Asked => "asked",
            Event::Printed(_) => "printed",
        })
        .collect();
    // The first line, then each reply's step before the next reply.
    let order = [
        "printed", "asked", "printed", "asked", "printed", "asked", "printed",
    ];
    assert_eq!(kinds, order);
    let printed = printed(&events);
    let first = "dry-run on the person's desktop: task \"open Ana's message\"\n";
    assert_eq!(printed[0], first);
    for (number, text) in printed.iter().enumerate().skip(1) {
        let head = format!("step {number}: the model said ");
        assert!(text.starts_with(&head), "{text}");
        assert_eq!(text.matches("\nstep ").count(), 0, "one step: {text}");
    }
    assert_eq!(
        printed[2],
        "step 2: the model said \"nope\"\n  nothing ran: it holds no command line\n"
    );
    // What printed as it went, and the end, is the whole text, once.
    let end = ran.end_text();
    assert_eq!(end, "done in 3 steps: the message is open\n");
    assert!(printed.iter().all(|text| !text.contains(end.trim_end())));
    assert_eq!(printed.concat() + &end, ran.to_text());
}

#[test]
fn a_streamed_step_is_escaped_and_cut_as_the_whole_text_is() {
    let long = hidden_and_long();
    let script = format!("click #7\nnope\u{200b}\n---\nset #4 \"{long}\"\n---\nfail \"{long}\"\n");
    let mut platform = desktop();
    let (ran, events) = stream("escaped", &script, &[], &mut platform);
    let printed = printed(&events);
    assert_eq!(printed.len(), 4, "the first line and three steps");
    let streamed = printed.concat();
    // The first line, two lines for the first step, five for the second
    // and two for the last, each escaped and cut.
    assert!(is_clean(&streamed, 10), "{streamed:.2000}");
    assert!(
        printed[1].contains("  nothing ran: `nope\\u{200b}` is no command line"),
        "{:.2000}",
        printed[1]
    );
    assert!(
        printed[2].contains("  set #4 \"\\u{200b}\\u{202e}\\u{2066}xxx"),
        "{:.2000}",
        printed[2]
    );
    assert!(printed[3].contains("  fail: \\u{200b}\\u{202e}\\u{2066}xxx"));
    assert!(printed.iter().all(|text| text.chars().count() < 2_500));
    assert_eq!(streamed + &ran.end_text(), ran.to_text());
}

/// The run of `script` with `config` and `options` on `platform`, through
/// `run_watched` as the command runs it: what printed as it went, and the
/// text still to print.
fn watched(
    name: &str,
    config: &str,
    script: &str,
    options: &[&str],
    platform: FakePlatform,
) -> (Vec<String>, String) {
    let (args, _files) = arguments(name, config, script, options);
    let log = Log::default();
    let mut out = Watched {
        log: Rc::clone(&log),
        unflushed: Vec::new(),
    };
    let (result, done) = run_watched(&args, Some(&mut out), &Typed::nothing(), |_, _| {
        Ok((Box::new(platform), None))
    });
    assert!(!done, "{name} is not done");
    let (rest, _) = result.expect("the run starts");
    let printed = log
        .borrow()
        .iter()
        .map(|event| match event {
            Event::Printed(text) => text.clone(),
            Event::Asked => panic!("the script's own model notes nothing"),
        })
        .collect();
    (printed, rest)
}

const BACKGROUND: [&str; 4] = ["--mode", "background", "--app", "mail"];

#[test]
fn a_run_that_ends_by_a_limit_a_refusal_or_the_stop_prints_its_end_once() {
    let limit = watched(
        "limit",
        "[run]\nmax_steps = 1\n",
        "click #7\n---\nclick #7\n",
        &[],
        desktop(),
    );
    // `#2` is Send, and nobody at the scripted desktop says yes.
    let refusal = watched("refusal", "", "click #2\n", &BACKGROUND, desktop());
    let mut platform = desktop();
    // The first look starts the stop key's watch; the presses come as
    // the second reply's line looks at the key.
    (0..3).for_each(|_| platform.press(&[]));
    let start = Instant::now();
    platform.press(&[start, start + Duration::from_millis(300)]);
    let stop = watched(
        "stop",
        "[limits]\nchange_looks = 0\n",
        "click #7\n---\nclick #7\n---\nfail \"went on\"\n",
        &BACKGROUND,
        platform,
    );
    for ((printed, rest), (steps, end)) in [
        (
            limit,
            (1, "stopped: the task took the 1 replies run.max_steps"),
        ),
        (
            refusal,
            (1, "stopped: a line waits for a yes from the person"),
        ),
        (
            stop,
            (
                2,
                "stopped by the person, with the stop key or `offhand stop`",
            ),
        ),
    ] {
        assert_eq!(printed.len(), steps + 1, "{printed:?}");
        assert!(rest.starts_with(end), "{rest}");
        assert_eq!(rest.matches('\n').count(), 1, "the end alone: {rest}");
        let whole = printed.concat() + &rest;
        assert_eq!(whole.matches(end).count(), 1, "{whole}");
    }
}
