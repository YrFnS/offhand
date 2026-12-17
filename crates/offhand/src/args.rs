//! Command-line argument parsing.

use std::path::PathBuf;

use offhand_core::error::{Error, ErrorCode};
use offhand_core::modes::Mode;

/// What the user asked for.
#[derive(Debug, PartialEq, Eq)]
pub enum Cli {
    Act(ActArgs),
    Help,
    Version,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct ActArgs {
    /// One command line per entry.
    pub lines: Vec<String>,
    pub stdin: bool,
    pub mode: Option<Mode>,
    pub config: Option<PathBuf>,
    pub json: bool,
}

pub fn parse(mut args: impl Iterator<Item = String>) -> Result<Cli, Error> {
    let Some(command) = args.next() else {
        return Ok(Cli::Help);
    };
    match command.as_str() {
        "act" => act(args),
        "help" | "--help" | "-h" => Ok(Cli::Help),
        "version" | "--version" | "-V" => Ok(Cli::Version),
        other => Err(invalid(format!("unknown command `{other}`"))),
    }
}

fn act(mut args: impl Iterator<Item = String>) -> Result<Cli, Error> {
    let mut parsed = ActArgs::default();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--help" | "-h" => return Ok(Cli::Help),
            "--json" => parsed.json = true,
            "--stdin" => parsed.stdin = true,
            "--mode" => parsed.mode = Some(value(&mut args, "--mode")?.parse()?),
            "--config" => parsed.config = Some(PathBuf::from(value(&mut args, "--config")?)),
            "--" => parsed.lines.extend(args.by_ref()),
            option if option.starts_with("--") => {
                return Err(invalid(format!("unknown option `{option}`")));
            }
            _ => parsed.lines.push(arg),
        }
    }
    if parsed.stdin != parsed.lines.is_empty() {
        return Err(invalid(
            "give command lines as arguments or pass --stdin, one or the other".to_owned(),
        ));
    }
    Ok(Cli::Act(parsed))
}

fn value(args: &mut impl Iterator<Item = String>, option: &str) -> Result<String, Error> {
    args.next()
        .ok_or_else(|| invalid(format!("{option} needs a value")))
}

fn invalid(message: String) -> Error {
    Error::new(ErrorCode::InvalidArgs, message)
}
