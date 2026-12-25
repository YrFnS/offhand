//! The arguments of `offhand run`.

use std::path::PathBuf;

use offhand_core::desktop::Desktop;
use offhand_core::error::Error;
use offhand_core::modes::Mode;

use super::values::handle;
use super::{Cli, Pick, invalid, pick, value};

#[derive(Debug, Default, PartialEq, Eq)]
pub struct RunArgs {
    /// The task, in the person's words.
    pub task: String,
    /// The file the scripted model reads its replies from.
    pub script: Option<PathBuf>,
    pub mode: Option<Mode>,
    /// The desktop this run names, if it names one.
    pub desktop: Option<Desktop>,
    /// The window the task is about.
    pub pick: Pick,
    pub config: Option<PathBuf>,
    pub json: bool,
    /// Whether each step is printed as a line of JSON as the run goes.
    pub json_lines: bool,
}

pub(super) fn parse(mut args: impl Iterator<Item = String>) -> Result<Cli, Error> {
    let mut parsed = RunArgs::default();
    let mut task = None;
    while let Some(arg) = args.next() {
        let option = arg.as_str();
        match option {
            "--help" | "-h" => return Ok(Cli::Help),
            "--json" => parsed.json = true,
            "--json-lines" => parsed.json_lines = true,
            "--script" => parsed.script = Some(PathBuf::from(value(&mut args, option)?)),
            "--mode" => parsed.mode = Some(value(&mut args, option)?.parse()?),
            "--desktop" => parsed.desktop = Some(value(&mut args, option)?.parse()?),
            "--config" => parsed.config = Some(PathBuf::from(value(&mut args, option)?)),
            "--window" => {
                let handle = handle(&value(&mut args, option)?)?;
                pick(&mut parsed.pick, Pick::Handle(handle))?;
            }
            "--app" => pick(&mut parsed.pick, Pick::App(value(&mut args, option)?))?,
            "--title" => pick(&mut parsed.pick, Pick::Title(value(&mut args, option)?))?,
            _ if option.starts_with("--") => {
                return Err(invalid(format!("unknown option `{option}`")));
            }
            _ if task.is_some() => {
                return Err(invalid(
                    "give the task as one argument, in quotes".to_owned(),
                ));
            }
            _ => task = Some(arg),
        }
    }
    if parsed.json && parsed.json_lines {
        return Err(invalid(
            "give --json, one result at the end, or --json-lines, one line for each step"
                .to_owned(),
        ));
    }
    let task = task.filter(|task| !task.trim().is_empty());
    parsed.task = task.ok_or_else(|| {
        invalid("run needs a task: offhand run \"what to do\" --script <file>".to_owned())
    })?;
    Ok(Cli::Run(parsed))
}
