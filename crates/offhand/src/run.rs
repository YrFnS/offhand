//! `offhand run`: one task, worked on by offhand's own loop, which is
//! core's `brain`.
//!
//! The model is a script when `--script` names a file of replies, one for
//! each turn. Without it, it is what the config file names: the person's
//! own CLI harness (see `harness`) or an HTTP endpoint (see `own_key`).
//! With neither the command says that no model is set up yet. The loop
//! runs the lines of each reply through a core session made as `offhand
//! act` and `offhand mcp` make theirs, in the mode and on the desktop the
//! command line chose. Nothing a reply holds chooses either.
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
//! says how the task ended once it has. `--json` prints the whole run as
//! one result at its end.

use std::ffi::{OsStr, OsString};
use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;
use std::{env, fs};

use offhand_core::brain::{self, End, Model, Scripted, Step, Task};
use offhand_core::config::{Config, Run};
use offhand_core::desktop::{Desktop, Shown};
use offhand_core::error::{Error, ErrorCode};
use offhand_core::modes::Mode;
use offhand_core::platform::{Platform, Window};
use offhand_core::session::Session;
use serde_json::Value;

use crate::args::{Pick, RunArgs};
use crate::observe::{COMMAND_LINE, choose};
use crate::{act_own, config_file, step_log, this_os};

use self::harness::Harness;
use self::own_key::OwnKey;

mod claude;
mod codex;
mod codex_events;
mod harness;
mod own_key;
mod print;
mod standby;
mod timing_file;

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
mod end_tests;
#[cfg(test)]
mod harness_tests;
#[cfg(test)]
mod notes_tests;
#[cfg(test)]
mod own_key_run_tests;
#[cfg(test)]
mod own_key_server;
#[cfg(test)]
mod own_key_tests;
#[cfg(test)]
mod print_tests;
#[cfg(test)]
mod standby_tests;
#[cfg(test)]
mod stream_tests;
#[cfg(test)]
mod timing_tests;

/// Where the replies of a run come from.
enum Asked<'a> {
    /// The file of replies the command line names.
    Script(&'a Path),
    /// The person's harness, which the config file names.
    Harness(Harness),
    /// The endpoint the config file names.
    OwnKey(OwnKey),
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
    let (result, done) = run_watched(args, out, |config, desktop| {
        this_os::watched(config, desktop, false)
    });
    let printed = crate::report("run", args.json, result);
    // The task was worked on, so its JSON says `ok`; how it ended decides
    // how the command ends.
    if done { printed } else { ExitCode::FAILURE }
}

/// `run_streamed` with a platform from `make`, which also says whether
/// the person is shown the agent's own desktop: the result as it is still
/// to be printed, and whether the task was done. With `out`, the text up
/// to the last step went there as the run went, and the result's text is
/// what follows it; with none, it is the whole text. When the person was
/// to be shown that desktop and was not, the result says so, as `offhand
/// act` does (see `act_own::unseen`).
pub fn run_watched(
    args: &RunArgs,
    out: Option<&mut dyn Write>,
    make: impl FnOnce(&Config, Desktop) -> Result<(Box<dyn Platform>, Option<Shown>), Error>,
) -> (Result<(String, Value), Error>, bool) {
    let (mut held, mut shown) = (None, None);
    let streamed = out.is_some();
    let result = run_streamed(args, out, Scripted::from_text, |config, desktop| {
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
        (text, outcome.to_json())
    };
    let result = result.map(|outcome| act_own::unseen(shown.as_ref(), printed(outcome)));
    (result, done)
}

/// `run_streamed` with the script's own model, printing nothing as it
/// goes: the tests read the text from the outcome.
#[cfg(test)]
pub fn run_on<'p>(
    args: &RunArgs,
    screen: impl FnOnce(&Config, Desktop) -> Result<&'p mut dyn Platform, Error>,
) -> Result<Outcome, Error> {
    run_streamed(args, None, Scripted::from_text, screen)
}

/// Works on the task of `args`, with the model `model` makes of the
/// script's text. `screen` is asked for the platform once the arguments,
/// the config and the script have passed, and is told which desktop the
/// platform is for: the one `--desktop` chose, or with none the
/// `default_desktop` setting (see `Desktop::of_run`).
///
/// With `out`, the text prints there as the run goes, each part flushed:
/// its first line once the run's window is settled and before the first
/// step, then each step once what became of it is known and before the
/// model is asked again. The line that says how the task ended is the
/// caller's to print (`Outcome::end_text`). A run that cannot start prints
/// nothing there, and a step that cannot be printed does not stop the run.
pub fn run_streamed<'p, M: Model>(
    args: &RunArgs,
    out: Option<&mut dyn Write>,
    model: impl FnOnce(&str) -> M,
    screen: impl FnOnce(&Config, Desktop) -> Result<&'p mut dyn Platform, Error>,
) -> Result<Outcome, Error> {
    let path = env::var_os("PATH");
    run_asked(args, out, model, path.as_deref(), screen)
}

/// `run_keyed`, with the key of an endpoint read from the environment.
fn run_asked<'p, M: Model>(
    args: &RunArgs,
    out: Option<&mut dyn Write>,
    model: impl FnOnce(&str) -> M,
    path: Option<&OsStr>,
    screen: impl FnOnce(&Config, Desktop) -> Result<&'p mut dyn Platform, Error>,
) -> Result<Outcome, Error> {
    run_keyed(args, out, model, path, &|name| env::var_os(name), screen)
}

/// `run_streamed`, with the harness of the config file looked for in the
/// folders of `path`, the value of `PATH`, and the key of its endpoint
/// taken from `key`, which gives the value of an environment variable.
/// The script the command line names is the model of a run that names
/// one; with none, the endpoint or the harness `harness.name` names; and
/// with neither the run asks nobody and says so.
fn run_keyed<'p, M: Model>(
    args: &RunArgs,
    mut out: Option<&mut dyn Write>,
    model: impl FnOnce(&str) -> M,
    path: Option<&OsStr>,
    key: &dyn Fn(&str) -> Option<OsString>,
    screen: impl FnOnce(&Config, Desktop) -> Result<&'p mut dyn Platform, Error>,
) -> Result<Outcome, Error> {
    let config = config_file::load(args.config.as_deref())?;
    // The key's variable is read only when the endpoint is the one asked.
    let endpoint = || OwnKey::new(&config.harness, key);
    let asked = match (&args.script, args.script.is_none().then(endpoint).flatten()) {
        (Some(script), _) => Asked::Script(script),
        (None, Some(endpoint)) => Asked::OwnKey(endpoint),
        (None, None) => Asked::Harness(Harness::new(&config.harness, path).ok_or_else(|| {
            Error::new(
                ErrorCode::Unsupported,
                "no model is set up yet: this build of offhand asks no model of its own. Pass \
                 --script <file> to run the task with replies written by hand, one for each \
                 turn and a line `---` between two",
            )
        })?),
    };
    let rules = config.risk_rules()?;
    let mode = args.mode.unwrap_or(config.default_mode);
    let desktop = Desktop::of_run(args.desktop, config.default_desktop, mode)?;
    let aside = Desktop::set_aside(args.desktop, config.default_desktop, mode);
    named(&args.pick, mode, desktop)?;
    let (mut scripted, mut harness, mut endpoint);
    // The model, and its word in the timing log.
    let (model, by): (&mut dyn Model, _) = match asked {
        Asked::Script(script) => {
            let replies = fs::read_to_string(script).map_err(|error| {
                let script = script.display();
                Error::new(
                    ErrorCode::Io,
                    format!("reading the script {script}: {error}"),
                )
            })?;
            scripted = model(&replies);
            (&mut scripted, step_log::MODEL)
        }
        Asked::Harness(found) => {
            harness = found;
            (&mut harness, config.harness.name.word())
        }
        Asked::OwnKey(found) => {
            endpoint = found;
            (&mut endpoint, config.harness.name.word())
        }
    };
    let used = config_file::used(args.config.as_deref());
    let mut log = timing_file::TimingFile::open(&config.timing, used.as_deref())?;
    let platform = screen(&config, desktop)?;
    let limits = config.limits.clone();
    let mut session = Session::unbound(mode, rules, limits, config.actions.clone())
        .with_confirmation(&config.safety)
        .with_person(&config.drive)
        .on_desktop(desktop)?;
    let app = match desktop {
        // The window is there before the task starts, and a run that
        // names none that is there ends here.
        Desktop::Person => {
            let window = choose(&args.pick, platform.windows()?, &COMMAND_LINE)?;
            session.bind(window.handle)?;
            Some(window.app)
        }
        Desktop::Own => None,
    };
    let task = Task {
        words: &args.task,
        run: &config.run,
        limits: &config.limits,
        app: app.as_deref(),
    };
    if let Some(out) = out.as_deref_mut() {
        show(out, &print::head(mode, desktop, aside, &args.task));
    }
    let mut steps = Vec::new();
    if let Some(log) = &mut log {
        log.start(mode, desktop, by);
    }
    let ended = brain::run(
        &task,
        &mut session,
        platform,
        model,
        &mut |platform| own_window(&args.pick, platform),
        &mut |step| {
            if let Some(out) = out.as_deref_mut() {
                show(out, &print::step_text(mode, steps.len() + 1, &step));
            }
            if let Some(log) = &mut log {
                log.step(steps.len() + 1, &step);
            }
            steps.push(step);
        },
    );
    if let Some(log) = &mut log {
        log.end(&ended, steps.len());
        if let Some(failed) = log.failed() {
            eprintln!("offhand: {failed}");
        }
    }
    let end = ended.end;
    Ok(Outcome {
        mode,
        desktop,
        aside,
        task: args.task.clone(),
        steps,
        end,
        bounds: config.run,
    })
}

/// Writes `text` to `out` and flushes it, so a person watching sees it
/// now. A write that fails is let go: the run is not stopped for it.
fn show(out: &mut dyn Write, text: &str) {
    _ = out.write_all(text.as_bytes()).and_then(|()| out.flush());
}

/// `invalid_args` for a run in `mode` on `desktop` whose window choice
/// cannot stand.
fn named(pick: &Pick, mode: Mode, desktop: Desktop) -> Result<(), Error> {
    let message = match (mode, desktop, pick) {
        (Mode::Background | Mode::Drive, Desktop::Person, Pick::Keyboard) => format!(
            "{} mode acts on one window: name it with --window, --app or --title. The window \
             that has the keyboard is not taken for it, since that is as a rule the one this \
             command was typed in",
            mode.as_str()
        ),
        (Mode::Background | Mode::Drive, Desktop::Own, Pick::Handle(_)) => {
            "--window names a window that was listed before this run, and the agent's own \
             desktop is made for the run, so nothing listed a window of it: leave --window \
             out, and the run takes the window its `open` line brings, or the one --app or \
             --title names"
                .to_owned()
        }
        // A dry run acts on nothing, so it may read the window that has
        // the keyboard as `offhand observe` does.
        (
            Mode::DryRun,
            Desktop::Person | Desktop::Own,
            Pick::Keyboard | Pick::Handle(_) | Pick::App(_) | Pick::Title(_),
        )
        | (
            Mode::Background | Mode::Drive,
            Desktop::Person,
            Pick::Handle(_) | Pick::App(_) | Pick::Title(_),
        )
        | (
            Mode::Background | Mode::Drive,
            Desktop::Own,
            Pick::Keyboard | Pick::App(_) | Pick::Title(_),
        ) => return Ok(()),
    };
    Err(Error::new(ErrorCode::InvalidArgs, message))
}

/// The window a session on the agent's own desktop takes once that desktop
/// has one: the one `pick` names there, or with no name the only one. The
/// model chooses none: its `open` line opened an app, and this is asked
/// before each look until it answers.
fn own_window(pick: &Pick, platform: &mut dyn Platform) -> Result<Window, Error> {
    let windows = platform.windows()?;
    match pick {
        Pick::Keyboard => match windows.as_slice() {
            [only] => Ok(only.clone()),
            [] => Err(Error::new(
                ErrorCode::StaleRef,
                "no window is on the agent's own desktop yet: an `open` line opens an app \
                 there, and a `wait` line after it gives a slow window time",
            )),
            [_, _, ..] => Err(Error::new(
                ErrorCode::InvalidArgs,
                "more than one window is on the agent's own desktop, and this run was told \
                 none by name: the person runs it again with --app or --title",
            )),
        },
        Pick::Handle(_) | Pick::App(_) | Pick::Title(_) => act_own::chosen(pick, platform, windows),
    }
}
