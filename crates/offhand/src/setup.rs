//! `offhand setup`, which bare `offhand` runs too until a harness starts it:
//! says in plain words what works on this computer, and adds offhand to the
//! settings of the harnesses that are on it.
//!
//! A settings file is another program's, so it changes only after the person
//! has seen the lines and typed yes, at a terminal. Nothing else is a yes: no
//! option, no answer from a pipe, and an empty line is a no.

pub mod change;
#[cfg(test)]
mod change_tests;
pub mod files;
#[cfg(test)]
pub mod files_tests;

use std::env;
use std::io::{self, IsTerminal as _};
use std::path::PathBuf;
use std::process::ExitCode;

use offhand_core::error::{Error, ErrorCode};
use offhand_core::modes::Mode;
use offhand_core::text::printable;

use self::change::Change;
use self::files::Found;
use crate::args::{DoctorArgs, SetupArgs};
use crate::mcp::print_config;
use crate::{doctor, envelope};

/// Asks a question whose answer is a yes or a no.
type Ask<'a> = &'a mut dyn FnMut(&str) -> Result<bool, Error>;

/// The person at the terminal, or a test in their place.
pub struct Person<'a> {
    pub tell: &'a mut dyn FnMut(&str) -> Result<(), Error>,
    /// Their answer to a question. None where they are not at a terminal.
    pub ask: Option<Ask<'a>>,
}

pub fn command(args: &SetupArgs) -> ExitCode {
    let result = found(args).and_then(|found| {
        let doctor = DoctorArgs {
            config: args.config.clone(),
            json: false,
        };
        let works = doctor::run(&doctor).plain();
        let mut tell = |text: &str| envelope::print(text);
        let mut ask = ask;
        let mut person = Person {
            tell: &mut tell,
            ask: is_at_terminal().then_some(&mut ask as _),
        };
        run_on(&works, mode(args), &found, &mut person)
    });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{}", envelope::failed(&error));
            ExitCode::FAILURE
        }
    }
}

/// Whether `offhand` with nothing after it was started by a person who has
/// not set it up: no harness on this computer starts it.
pub fn is_first_start() -> bool {
    let connected = |found: Vec<Found>| found.iter().any(Found::is_connected);
    is_at_terminal() && found(&SetupArgs::default()).is_ok_and(|found| !connected(found))
}

pub fn first_start() -> ExitCode {
    let code = command(&SetupArgs::default());
    // A double click on Windows opens a terminal that closes with offhand.
    if cfg!(windows) && envelope::print("\nPress Enter to end.\n").is_ok() {
        _ = io::stdin().read_line(&mut String::new());
    }
    code
}

fn is_at_terminal() -> bool {
    io::stdin().is_terminal() && io::stdout().is_terminal()
}

/// The mode a harness starts offhand in. A server in the default mode of the
/// config, a dry run, would do nothing the person asks of their agent.
fn mode(args: &SetupArgs) -> Mode {
    args.mode.unwrap_or(Mode::Background)
}

fn found(args: &SetupArgs) -> Result<Vec<Found>, Error> {
    let (exe, config) = print_config::started(args.config.as_deref())?;
    let run = (Some(mode(args)), None);
    let args = print_config::arguments(false, run, false, config.as_deref());
    let home = env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" });
    let home = home.filter(|home| !home.is_empty()).map(PathBuf::from);
    Ok(files::find(
        home.as_deref(),
        &|name| env::var_os(name),
        &exe,
        &args,
    ))
}

/// Asks at the terminal. Only `y` and `yes` are a yes.
fn ask(question: &str) -> Result<bool, Error> {
    envelope::print(question)?;
    let mut answer = String::new();
    let failed = |error| Error::new(ErrorCode::Io, format!("reading your answer: {error}"));
    if io::stdin().read_line(&mut answer).map_err(failed)? == 0 {
        // The line of the question ends here, not with an Enter.
        envelope::print("\n")?;
    }
    let answer = answer.trim();
    Ok(["y", "yes"]
        .iter()
        .any(|yes| answer.eq_ignore_ascii_case(yes)))
}

pub fn run_on(
    works: &str,
    mode: Mode,
    found: &[Found],
    person: &mut Person<'_>,
) -> Result<(), Error> {
    (person.tell)(&format!(
        "offhand lets an AI agent use your computer while you keep using it.\n\n\
         What works on this computer:\n\n{works}\n`offhand doctor` says more of each.\n\n"
    ))?;
    if found.is_empty() {
        return (person.tell)(
            "No settings of Claude Code, Codex, Cursor or OpenCode were found for you here, so \
             there is nothing to connect. `offhand mcp --print-config` prints what to paste into \
             the settings of an agent, and `offhand help` lists what else offhand does.\n",
        );
    }
    (person.tell)(&format!(
        "An agent uses offhand once its own settings file names it. {}\n",
        may(mode)
    ))?;
    let mut failed = Vec::new();
    for found in found {
        let name = found.harness.name;
        let file = printable(&found.file.display().to_string());
        (person.tell)(&format!("\n{name}, {file}\n"))?;
        let text = match &found.change {
            Ok(Change::Has) => {
                (person.tell)("  It names offhand already. Nothing to do.\n")?;
                continue;
            }
            Ok(Change::Add { text, .. }) => text,
            Err(why) => {
                (person.tell)(&format!(
                    "  offhand leaves this file alone: {}. `offhand mcp --print-config` prints \
                     what to add to it yourself.\n",
                    printable(why)
                ))?;
                continue;
            }
        };
        (person.tell)(&shown(found, text))?;
        let Some(ask) = &mut person.ask else {
            (person.tell)(
                "  Nothing was changed. To have offhand add this, run `offhand setup` at a \
                 terminal and answer there.\n",
            )?;
            continue;
        };
        let said = if !ask(&format!("  Connect {name}? [y/N] "))? {
            "  Not connected. Nothing was changed.\n".to_owned()
        } else if let Err(error) = found.add() {
            failed.push(name);
            format!(
                "  Not connected: {}. The file is as it was.\n",
                printable(&error.to_string())
            )
        } else {
            format!(
                "  Connected. Start {name} again, and ask it for something in one of your \
                 windows.\n  To undo this, delete those lines.\n"
            )
        };
        (person.tell)(&said)?;
    }
    if failed.is_empty() {
        return Ok(());
    }
    let message = format!("{} could not be connected", failed.join(" and "));
    Err(Error::new(ErrorCode::Io, message))
}

/// What an agent may do through a server in `mode`.
const fn may(mode: Mode) -> &'static str {
    match mode {
        Mode::DryRun => "Started as below it only shows what it would do, and does nothing.",
        Mode::Guide => {
            "Started as below it may read your windows and draw over them to show you where to \
             press, and does nothing itself."
        }
        Mode::Background => {
            "Started as below it may read your windows and work in them behind the one you use, \
             and never takes your mouse or keyboard. A step that sends, deletes, pays or signs \
             in asks you first."
        }
        Mode::Auto | Mode::Drive => {
            "Started as below it may read your windows, work in them, and use your mouse and \
             keyboard; your own use of them pauses it. A step that sends, deletes, pays or signs \
             in asks you first."
        }
    }
}

/// The change as the person is asked about it: where it goes, and every line
/// that is added.
fn shown(found: &Found, text: &str) -> String {
    let place = match (&found.before, found.harness.within) {
        (None, _) => "This file is made".to_owned(),
        (Some(_), None) => "These lines are added at its end, and nothing else changes".to_owned(),
        (Some(_), Some(within)) => format!(
            "These lines are added in `{}`, and nothing else changes",
            within.join("` in `")
        ),
    };
    let lines: String = text
        .trim_matches(['\r', '\n'])
        .lines()
        .map(|line| format!("  + {}\n", printable(line)))
        .collect();
    format!("  {place}:\n{lines}")
}
