//! The arguments of `offhand stop`.

use std::path::PathBuf;

use offhand_core::error::Error;

use super::{Cli, invalid, unexpected, value};

#[derive(Debug, Default, PartialEq, Eq)]
pub struct StopArgs {
    /// The agent to stop, by its number in `offhand agents`. None stops
    /// every one, which `--all` asks for.
    pub number: Option<u32>,
    /// The agent's id in `offhand agents --json`: another one that has the
    /// number is then left alone.
    pub id: Option<String>,
    pub config: Option<PathBuf>,
    pub json: bool,
}

pub(super) fn parse(mut args: impl Iterator<Item = String>) -> Result<Cli, Error> {
    let (mut parsed, mut all) = (StopArgs::default(), false);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--help" | "-h" => return Ok(Cli::Help),
            "--json" => parsed.json = true,
            "--all" => all = true,
            "--id" => parsed.id = Some(value(&mut args, "--id")?),
            "--config" => parsed.config = Some(PathBuf::from(value(&mut args, "--config")?)),
            option if option.starts_with("--") => return Err(unexpected(option)),
            _ if parsed.number.is_none() => {
                let number = arg.parse().ok();
                let wrong = || invalid(format!("`{arg}` is not the number of an agent"));
                parsed.number = Some(number.ok_or_else(wrong)?);
            }
            other => return Err(unexpected(other)),
        }
    }
    if all == parsed.number.is_some() {
        return Err(invalid(
            "stop needs the number of one agent, as `offhand agents` lists it, or --all".to_owned(),
        ));
    }
    if all && parsed.id.is_some() {
        return Err(invalid(
            "--id names one agent, so not with --all".to_owned(),
        ));
    }
    Ok(Cli::Stop(parsed))
}
