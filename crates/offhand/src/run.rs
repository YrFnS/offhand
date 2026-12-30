//! `offhand run`: one task, worked on by offhand's own loop, which is
//! core's `brain`.
//!
//! The model is a script when `--script` names a file of replies, one for
//! each turn. Without it, it is what the config file names: the person's
//! own CLI harness (see `harness`) or an HTTP endpoint (see `own_key`).
//! With neither the command says that no model is set up yet. The loop
//! runs the lines of each reply through a core session made as `offhand
//! act` and `offhand mcp` make theirs, in the mode and on the desktop the
//! command line chose. Nothing a reply holds chooses either. Before the
//! first of a screen goes to a harness or an endpoint, the person is asked
//! (see `first`).
//!
//! On the person's desktop the task is about the window the command line
//! names, which is there before the first step, and a real mode needs it
//! named. On the agent's own desktop, which is made for the run and starts
//! empty, the session has no window until a line of the model's opened an
//! app: it then takes the window `--app` or `--title` names, or with
//! neither the one window that desktop has.
//!
//! A dry run reads its window and judges every line of every reply as a
//! real run would, and does nothing, so the window reads the same at each
//! step (see `brain`).
//!
//! The text prints as the run goes: its first line before the first step,
//! each step as soon as what became of it is known, and the line that
//! says how the task ended once it has, with what the run cost in tokens
//! where the model's service said so (see `tokens`). `--json` prints the whole run as
//! one result at its end, and `--json-lines` a line of JSON where the text
//! prints a step (see `json_lines`).

use std::cell::RefCell;
use std::env;
use std::ffi::{OsStr, OsString};
use std::io::{self, Write};
use std::process::ExitCode;
use std::time::Instant;

use offhand_core::brain::{self, End, Model, Scripted, Step, Task};
use offhand_core::config::{Config, Run};
use offhand_core::desktop::{Desktop, Shown};
use offhand_core::error::Error;
use offhand_core::modes::Mode;
use offhand_core::platform::Platform;
use offhand_core::session::Session;
use serde_json::Value;

use crate::agents::seat;
use crate::args::RunArgs;
use crate::envelope::{report_as, report_line};
use crate::history::{self, Finished};
use crate::observe::{COMMAND_LINE, choose};
use crate::step_log::state;
use crate::{act_own, config_file, this_os};

use self::asked::Asked;
use self::timing_file::TimingFile;
use self::told::Told;
pub use self::typed::Typed;
use self::window::{named, own_window};

mod acp;
mod answer;
mod api;
mod asked;
mod claude;
mod codex;
mod codex_events;
mod effort;
mod first;
#[cfg(test)]
mod first_tests;
mod harness;
mod kept;
#[cfg(test)]
mod kept_tests;
mod key;
pub use self::key::sendable;
pub mod models;
mod own_key;
mod parts;
mod print;
mod session;
mod standby;
mod timing_file;
mod tokens;
mod told;
mod typed;
mod window;

mod json_lines;
#[cfg(test)]
mod json_lines_tests;

#[cfg(test)]
mod acp_tests;
#[cfg(test)]
mod api_tests;
#[cfg(test)]
mod asked_tests;
#[cfg(test)]
mod auto_tests;
#[cfg(test)]
mod claude_tests;
#[cfg(test)]
mod codex_inert_tests;
#[cfg(test)]
mod codex_stream_tests;
#[cfg(test)]
mod codex_tests;
#[cfg(test)]
mod config_tests;
#[cfg(test)]
mod done_tests;
#[cfg(test)]
mod effort_tests;
#[cfg(test)]
mod end_tests;
#[cfg(test)]
mod harness_tests;
#[cfg(test)]
mod key_tests;
#[cfg(test)]
mod models_tests;
#[cfg(test)]
mod notes_tests;
#[cfg(test)]
mod own_key_run_tests;
#[cfg(test)]
mod own_key_server;
#[cfg(test)]
mod own_key_tests;
#[cfg(test)]
mod parts_tests;
#[cfg(test)]
mod picture_tests;
#[cfg(test)]
mod print_tests;
#[cfg(test)]
mod session_tests;
#[cfg(test)]
mod standby_tests;
#[cfg(test)]
mod stream_tests;
#[cfg(test)]
mod timing_tests;
#[cfg(test)]
mod tokens_again_tests;
#[cfg(test)]
mod tokens_tests;
#[cfg(test)]
mod typed_tests;
#[cfg(test)]
mod with;
#[cfg(test)]
use with::{run_asked, run_keyed};
#[cfg(test)]
pub use with::{run_on, run_streamed};

/// What a run is lent beside its arguments.
struct Given<'a, 'o> {
    /// Where the run prints as it goes. None: nowhere.
    out: Option<&'a mut (dyn Write + 'o)>,
    /// What the person types meanwhile.
    typed: &'a Typed,
    /// The value of `PATH`.
    path: Option<&'a OsStr>,
    /// The value of an environment variable.
    key: &'a dyn Fn(&str) -> Option<OsString>,
}

/// What became of a task.
pub struct Outcome {
    mode: Mode,
    desktop: Desktop,
    /// The sentence of a run that is not on the desktop asked for (see
    /// `Desktop::set_aside`).
    aside: Option<&'static str>,
    task: String,
    /// Every reply of the model, oldest first, with what became of it.
    steps: Vec<Step>,
    /// Each task the person typed in the place of the one before, with how
    /// many steps were taken by then.
    new_tasks: Vec<(usize, String)>,
    end: End,
    /// The `[run]` settings the task was bounded by.
    bounds: Run,
}

/// `offhand run`, on this computer: prints what became of the task, each
/// step as it happens unless `--json` was asked for, and ends with 0 only
/// for a task that was done.
pub fn command(args: &RunArgs) -> ExitCode {
    let mut stdout = io::stdout();
    let out = (!args.json).then_some(&mut stdout as &mut dyn Write);
    let typed = Typed::at_the_terminal();
    let (result, done) = run_watched(args, out, &typed, |config, desktop| {
        this_os::watched(config, desktop, false)
    });
    // A task that was not done ends the command with 1, and what became
    // of it is printed all the same.
    if args.json_lines {
        report_line("run", result, done)
    } else {
        report_as("run", args.json, result, done)
    }
}

/// `run_given` with a platform from `make`, which also says whether
/// the person is shown the agent's own desktop: the result as it is still
/// to be printed, and whether the task was done. With `out`, the text up
/// to the last step went there as the run went, and the result's text is
/// what follows it; with none, it is the whole text. With `--json-lines`
/// the lines go to `out` in place of the text, and the result's JSON is
/// what the last line holds. When the person was
/// to be shown that desktop and was not, the result says so, as `offhand
/// act` does (see `act_own::unseen`).
pub fn run_watched(
    args: &RunArgs,
    out: Option<&mut dyn Write>,
    typed: &Typed,
    make: impl FnOnce(&Config, Desktop) -> Result<(Box<dyn Platform>, Option<Shown>), Error>,
) -> (Result<(String, Value), Error>, bool) {
    let (mut held, mut shown) = (None, None);
    let streamed = out.is_some();
    let path = env::var_os("PATH");
    let given = Given {
        out,
        typed,
        path: path.as_deref(),
        key: &|name| env::var_os(name),
    };
    let result = run_given(args, given, Scripted::from_text, |config, desktop| {
        let (platform, watch) = make(config, desktop)?;
        shown = watch;
        Ok(held.insert(platform).as_mut())
    });
    // What is true of the watch window now, at the end of the run.
    let shown = shown
        .zip(held.as_mut())
        .map(|(shown, platform)| shown.now(platform.shown_to_person()));
    let done = result.as_ref().is_ok_and(Outcome::done);
    let printed = |outcome: Outcome| {
        let text = if streamed {
            outcome.end_text()
        } else {
            outcome.to_text()
        };
        let data = if args.json_lines {
            json_lines::end(&outcome)
        } else {
            outcome.to_json()
        };
        (text, data)
    };
    let result = result.map(|outcome| act_own::unseen(shown.as_ref(), printed(outcome)));
    (result, done)
}

/// Works on the task of `args`, with the model `model` makes of the
/// script's text. `screen` is asked for the platform once the arguments,
/// the config and the script have passed, and is told which desktop the
/// platform is for: the one `--desktop` chose, or with none the
/// `default_desktop` setting (see `Desktop::of_run`).
///
/// With `out` in `given`, the text prints there as the run goes, each part flushed:
/// its first line once the run's window is settled and before the first
/// step, then each step once what became of it is known and before the
/// model is asked again. The line that says how the task ended is the
/// caller's to print (`Outcome::end_text`). A run that cannot start prints
/// nothing there, and a step that cannot be printed does not stop the run.
///
/// The harness of the config file is looked for in the folders of `given`'s
/// `path`, and the key of its endpoint is taken from its `key`. The script
/// the command line names is the model of a run that names one; with none,
/// the endpoint or the harness `harness.name` names; and with neither the run
/// asks nobody and says so (see `Asked`).
fn run_given<'p, M: Model>(
    args: &RunArgs,
    given: Given<'_, '_>,
    model: impl FnOnce(&str) -> M,
    screen: impl FnOnce(&Config, Desktop) -> Result<&'p mut dyn Platform, Error>,
) -> Result<Outcome, Error> {
    let begun = Instant::now();
    let config = config_file::load(args.config.as_deref())?;
    let asked = Asked::of(args, &config, given.path, given.key)?;
    let rules = config.risk_rules()?;
    let mode = args.mode.unwrap_or(config.default_mode);
    let desktop = Desktop::of_run(args.desktop, config.default_desktop, mode)?;
    let aside = Desktop::set_aside(args.desktop, config.default_desktop, mode);
    named(&args.pick, mode, desktop)?;
    let service = asked.service(&config.harness);
    // The model, and its word in the timing log.
    let (mut model, by) = asked.model(model, &config)?;
    let used = config_file::used(args.config.as_deref());
    let log = TimingFile::open(&config.timing, used.as_deref())?;
    let platform = screen(&config, desktop)?;
    let limits = config.limits.clone();
    let mut session = Session::unbound(mode, rules, limits, config.actions.clone())
        .with_confirmation(&config.safety)
        .with_person(&config.drive)
        .with_marks(&config.marks)
        .with_questions(config.run.max_questions)
        .with_seat(seat(&config, "run", mode, desktop))
        .on_desktop(desktop)?;
    let app = match desktop {
        // The window is there before the task starts, and a run that
        // names none that is there ends here.
        Desktop::Person => {
            let window = choose(&args.pick, platform.windows()?, &COMMAND_LINE)?;
            session.bind_to(&window)?;
            Some(window.app)
        }
        Desktop::Own => None,
    };
    if let Some(service) = &service {
        // Before anything of the screen is sent to it (see `first`).
        first::allowed(service, &config, platform)?;
    }
    let told = Told {
        out: given.out,
        json_lines: args.json_lines,
        mode,
        log,
        steps: Vec::new(),
        new_tasks: Vec::new(),
    };
    let told = RefCell::new(told);
    let typed = || {
        let task = given.typed.last()?;
        told.borrow_mut().new_task(&task);
        Some(task)
    };
    let task = Task {
        words: &args.task,
        run: &config.run,
        limits: &config.limits,
        app: app.as_deref(),
        pictures: config.harness.pictures.then_some(&config.screenshot),
        plain: config.run.plain_commands && args.script.is_none(),
        typed: &typed,
    };
    (told.borrow_mut()).start(desktop, aside, &args.task, given.typed.listens());
    if let Some(log) = &mut told.borrow_mut().log {
        log.start(mode, desktop, by, session.real_input());
    }
    let ended = brain::run(
        &task,
        &mut session,
        platform,
        &mut *model,
        &mut |platform, windows| match desktop {
            Desktop::Person => choose(&args.pick, windows, &COMMAND_LINE),
            Desktop::Own => own_window(&args.pick, platform, windows),
        },
        &mut |step| told.borrow_mut().step(step),
    );
    let mut told = told.into_inner();
    if let Some(log) = &mut told.log {
        log.end(&ended, told.steps.len(), session.real_input());
        if let Some(failed) = log.failed() {
            eprintln!("offhand: {failed}");
        }
    }
    history::add(
        &config.run,
        used.as_deref(),
        &Finished {
            task: &args.task,
            new_tasks: &told.new_tasks,
            mode,
            desktop,
            state: state(&ended.end),
            steps: told.steps.len(),
            took: begun.elapsed(),
        },
    );
    let end = ended.end;
    Ok(Outcome {
        mode,
        desktop,
        aside,
        task: args.task.clone(),
        steps: told.steps,
        new_tasks: told.new_tasks,
        end,
        bounds: config.run,
    })
}
