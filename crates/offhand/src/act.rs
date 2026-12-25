//! `offhand act`: parse the lines, then show what a dry run would do, or run
//! them on one window through core's session, as `offhand mcp` does.
//!
//! Two runs of the command line share no memory, so a real mode cannot ask
//! core whether a ref is from the current snapshot. It asks the screen:
//! `offhand observe` prints the mark of the snapshot it shows, `--snapshot`
//! hands that mark back, and the lines run only while the window still has
//! it. The mark holds the window's handle, so no other window has it.

use std::fmt::Write as _;
use std::io::Read;

use offhand_core::actions::{Command, parse_batch};
use offhand_core::config::Config;
use offhand_core::desktop::Desktop;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::modes::Mode;
use offhand_core::platform::Platform;
use offhand_core::safety::{Decision, check};
use offhand_core::session::{BatchResult, Screen, Session, held_lines};
use offhand_core::text::printable;
use serde_json::{Value, json};

use crate::act_text::{add_asides, add_ways, asides, held, ways_line};
use crate::agents::seat;
use crate::args::{ActArgs, Pick};
use crate::config_file;
use crate::observe::{COMMAND_LINE, choose};

/// What the command did.
pub enum Outcome {
    Planned(Plan),
    Ran(Box<Ran>),
}

/// What a dry run would do, step by step.
pub struct Plan {
    on: On,
    steps: Vec<(Command, Decision)>,
}

/// What became of a batch that a real mode started on a window.
pub struct Ran {
    on: On,
    result: BatchResult,
    /// What `--text` asked for, when no line stopped the batch.
    held: Option<(String, Value)>,
}

/// Where a run is: its mode, its desktop, and the sentence of a run that is
/// not on the desktop asked for (see `Desktop::set_aside`).
#[derive(Clone, Copy)]
struct On {
    mode: Mode,
    desktop: Desktop,
    aside: Option<&'static str>,
}

impl On {
    /// How a result begins: the mode and the desktop, then `what` became
    /// of the lines, then `aside` on a line of its own.
    fn head(self, what: &str) -> String {
        let (mode, desktop) = (self.mode.as_str(), self.desktop.named());
        let aside = self.aside.map(|said| format!("{said}\n"));
        format!("{mode} on {desktop}: {what}\n{}", aside.unwrap_or_default())
    }
}

/// `run_on` for a command line that names no desktop, with a platform
/// that is the same whatever the desktop: what this module's tests run.
#[cfg(test)]
pub fn run<'p>(
    args: &ActArgs,
    stdin: &mut dyn Read,
    screen: impl FnOnce(&Config) -> Result<&'p mut dyn Platform, Error>,
) -> Result<Outcome, Error> {
    run_on(args, None, stdin, |config, _| screen(config))
}

/// `screen` is asked for the platform only by a real mode, once the
/// arguments, the config and the lines have passed, and is told which
/// desktop the platform is for: the one `--desktop` chose, or with none
/// the `default_desktop` setting (see `Desktop::of_run`).
pub fn run_on<'p>(
    args: &ActArgs,
    chosen: Option<Desktop>,
    stdin: &mut dyn Read,
    screen: impl FnOnce(&Config, Desktop) -> Result<&'p mut dyn Platform, Error>,
) -> Result<Outcome, Error> {
    let config = config_file::load(args.config.as_deref())?;
    let rules = config.risk_rules()?;
    let mode = args.mode.unwrap_or(config.default_mode);
    let desktop = Desktop::of_run(chosen, config.default_desktop, mode)?;
    let aside = Desktop::set_aside(chosen, config.default_desktop, mode);
    let on = On {
        mode,
        desktop,
        aside,
    };
    let target = match (mode, desktop) {
        (Mode::DryRun, Desktop::Person | Desktop::Own) => None,
        (Mode::Background | Mode::Auto | Mode::Drive, Desktop::Person) => Some(target(args, mode)?),
        // That desktop is made for this run, so no mark names a window of it.
        (Mode::Background | Mode::Auto | Mode::Drive, Desktop::Own) => {
            crate::act_own::check(args)?;
            Some((&args.pick, ""))
        }
    };
    let text = if args.stdin {
        read_stdin(stdin, config.limits.stdin_bytes)?
    } else {
        args.lines.join("\n")
    };
    // Windows tools often put a byte-order mark in front of piped text.
    let text = text.trim_start_matches('\u{feff}');
    let batch = parse_batch(text, config.limits.batch_lines)?;
    if batch.is_empty() {
        return Err(Error::new(
            ErrorCode::InvalidCommand,
            "no commands were given",
        ));
    }
    let Some((pick, mark)) = target else {
        let steps = held_lines(&batch)?
            .iter()
            .map(|command| {
                // No snapshot exists in a dry run, so the gate judges the command alone.
                (command.clone(), check(command, None, None, &rules))
            })
            .collect();
        return Ok(Outcome::Planned(Plan { on, steps }));
    };
    crate::act_point::no_point(&batch)?;
    let platform = screen(&config, desktop)?;
    let limits = config.limits.clone();
    let mut session = Session::unbound(mode, rules, limits, config.actions.clone())
        .with_confirmation(&config.safety)
        .with_person(&config.drive)
        .with_marks(&config.marks)
        .with_seat(seat(&config, "act", mode, desktop))
        .on_desktop(desktop)?;
    let ran = |session: &mut Session, platform: &mut dyn Platform, marked, result: BatchResult| {
        let text = args.text.as_deref().filter(|_| result.stopped.is_none());
        let window = (marked, result.began);
        let held = text.map(|text| held(session, platform, text, window, &config.limits));
        Ok(Outcome::Ran(Box::new(Ran { on, result, held })))
    };
    match desktop {
        Desktop::Person => {}
        Desktop::Own => {
            let result = crate::act_own::run(&mut session, platform, pick, &batch)?;
            return ran(&mut session, platform, None, result);
        }
    }
    let window = choose(pick, platform.windows()?, &COMMAND_LINE)?;
    session.bind_to(&window)?;
    let made_by = platform.made_by(window.handle);
    let (number, snapshot) = session.observe(platform)?;
    if snapshot.mark(window.handle, made_by) != mark {
        return Err(Error::new(
            ErrorCode::StaleRef,
            "the window is not the one --snapshot's mark was read from, or not as it was \
             then, so no line was run; run `offhand observe` again and pass the mark it prints",
        ));
    }
    let mut own = window.handle;
    let result = session.run_opening(platform, number, &batch, &mut |_, windows| {
        let window = choose(pick, windows, &COMMAND_LINE)?;
        own = window.handle;
        Ok(window)
    })?;
    ran(&mut session, platform, Some(own), result)
}

/// Standard input as text, refused whole when it holds more than `most`
/// bytes: one byte past them is read, never the rest, so input that does
/// not end is refused too.
fn read_stdin(stdin: &mut dyn Read, most: usize) -> Result<String, Error> {
    let failed = |error: std::io::Error| {
        Error::new(ErrorCode::Io, format!("reading standard input: {error}"))
    };
    let past = u64::try_from(most).map_or(u64::MAX, |most| most.saturating_add(1));
    let mut bytes = Vec::new();
    stdin.take(past).read_to_end(&mut bytes).map_err(failed)?;
    if bytes.len() > most {
        return Err(Error::new(
            ErrorCode::InvalidCommand,
            format!(
                "standard input holds more than the {most} bytes limits.stdin_bytes allows, \
                 so no line was run"
            ),
        ));
    }
    // Read from the bytes, so text that is not UTF-8 fails as a read of
    // standard input always has.
    let mut text = String::new();
    bytes.as_slice().read_to_string(&mut text).map_err(failed)?;
    Ok(text)
}

/// The window choice and the mark that a real mode cannot do without.
fn target(args: &ActArgs, mode: Mode) -> Result<(&Pick, &str), Error> {
    match (&args.pick, args.snapshot.as_deref()) {
        (Pick::Handle(_) | Pick::App(_) | Pick::Title(_), Some(mark)) => Ok((&args.pick, mark)),
        (Pick::Keyboard, Some(_) | None)
        | (Pick::Handle(_) | Pick::App(_) | Pick::Title(_), None) => Err(Error::new(
            ErrorCode::InvalidArgs,
            format!(
                "{} mode acts on one window as `offhand observe` showed it: pass that window \
                 with --window, --app or --title, and with --snapshot the mark from the first \
                 line observe printed",
                mode.as_str()
            ),
        )),
    }
}

impl Outcome {
    pub fn to_text(&self) -> String {
        match self {
            Self::Planned(plan) => plan.to_text(),
            Self::Ran(ran) => ran.to_text(),
        }
    }

    pub fn to_json(&self) -> Value {
        match self {
            Self::Planned(plan) => plan.to_json(),
            Self::Ran(ran) => ran.to_json(),
        }
    }

    /// True when a line stopped the batch, which ends the command with 1.
    pub const fn stopped(&self) -> bool {
        match self {
            Self::Planned(_) => false,
            Self::Ran(ran) => ran.result.stopped.is_some(),
        }
    }
}

impl Plan {
    pub fn to_text(&self) -> String {
        let mut text = self.on.head("nothing was done");
        text.push_str(
            "no screen was read: a name in a line was checked, and no other label or password \
             field\n",
        );
        for (command, decision) in &self.steps {
            // Writing to a String cannot fail.
            let _ = match decision {
                Decision::Allow => writeln!(text, "  allow    {command}"),
                Decision::Confirm(reason) => writeln!(text, "  confirm  {command}    ({reason})"),
            };
        }
        text
    }

    pub fn to_json(&self) -> Value {
        let steps: Vec<Value> = self
            .steps
            .iter()
            .map(|(command, decision)| match decision {
                Decision::Allow => json!({ "command": command.to_string(), "decision": "allow" }),
                Decision::Confirm(reason) => json!({
                    "command": command.to_string(),
                    "decision": "confirm",
                    "reason": reason,
                }),
            })
            .collect();
        // `screen_read` is false until a snapshot feeds the gate: of the label
        // rules only the names the lines give were judged, and no password
        // field was.
        json!({
            "mode": self.on.mode.as_str(),
            "desktop": self.on.desktop.as_str(),
            "screen_read": false,
            "steps": steps,
        })
    }
}

impl Ran {
    /// The lines that ran, then, when one stopped the batch, that line with
    /// its error code and how many lines were dropped, then in auto mode
    /// how each ran, then what the session saw of its window afterwards, then
    /// that the session is now paused, where only this says so: what the MCP tool `act` says, after the mode.
    pub fn to_text(&self) -> String {
        let mut text = self.on.head(&format!("ran {}", lines(self.result.done)));
        if let Some(stop) = &self.result.stopped {
            // The message can repeat text from the screen. Writing to a
            // String cannot fail.
            let _ = writeln!(
                text,
                "line {} stopped the batch: {}: {}\ndropped {}",
                stop.line,
                stop.error.code.as_str(),
                printable(&stop.error.message),
                lines(self.result.dropped)
            );
        }
        let after = [
            ways_line(&self.result),
            screen_line(&self.result.screen),
            asides(&self.result),
        ];
        for line in after.into_iter().flatten() {
            text.push_str(&line);
            text.push('\n');
        }
        if let Some((lines, _)) = &self.held {
            text.push_str(lines);
        }
        text
    }

    pub fn to_json(&self) -> Value {
        let stopped = self.result.stopped.as_ref().map(|stop| {
            json!({
                "line": stop.line,
                "code": stop.error.code.as_str(),
                "message": stop.error.message,
            })
        });
        let mut data = json!({
            "mode": self.on.mode.as_str(),
            "desktop": self.on.desktop.as_str(),
            "screen_read": true,
            "done": self.result.done,
            "stopped": stopped,
            "dropped": self.result.dropped,
            "screen": screen_json(&self.result.screen),
        });
        add_ways(&mut data, &self.result);
        add_asides(&mut data, &self.result);
        if let Some((_, held)) = &self.held {
            data["text"] = held.clone();
        }
        data
    }
}

/// What a batch saw of its window after the lines that ran, as `--json`
/// gives it: always `state`, `looks` and `error`. `looks` is the look that
/// showed the change when the state is `changed`, and otherwise how many
/// looks showed none. `error` is null unless the state is `unknown`, and
/// then says why the next look was not taken. The state `already` is that
/// of a batch that did not look because nothing was done: each element
/// already was as its line asks.
pub fn screen_json(screen: &Screen) -> Value {
    let (state, looks, error) = match screen {
        Screen::NotLooked => ("not_looked", 0, None),
        Screen::Already => ("already", 0, None),
        Screen::Changed { looks } => ("changed", *looks, None),
        Screen::Unchanged { looks } => ("unchanged", *looks, None),
        Screen::Unknown { looks, error } => ("unknown", *looks, Some(error)),
    };
    let error = error.map(|error| json!({ "code": error.code.as_str(), "message": error.message }));
    json!({ "state": state, "looks": looks, "error": error })
}

/// The line that says what a batch saw of its window after the lines that
/// ran, as `offhand act` and the MCP tool `act` both end with it. None when
/// it did not look. The error's message can repeat text from the screen.
pub fn screen_line(screen: &Screen) -> Option<String> {
    let looks = |count: u32| match count {
        1 => "1 look".to_owned(),
        _ => format!("{count} looks"),
    };
    match screen {
        Screen::NotLooked => None,
        Screen::Already => {
            Some("nothing to change: each element already was as its line asks".to_owned())
        }
        Screen::Changed { looks } => Some(format!("screen changed, seen at look {looks}")),
        Screen::Unchanged { looks: count } => {
            Some(format!("no screen change seen in {}", looks(*count)))
        }
        Screen::Unknown {
            looks: count,
            error,
        } => Some(format!(
            "screen not read after {}: {}: {}",
            looks(*count),
            error.code.as_str(),
            printable(&error.message)
        )),
    }
}

// shortcut: the MCP tool `act` keeps a private copy of this, which
// `offhand run` shares; give the tool this one when its text next changes.
pub fn lines(count: usize) -> String {
    if count == 1 {
        "1 line".to_owned()
    } else {
        format!("{count} lines")
    }
}
