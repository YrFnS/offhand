//! The arguments of `offhand replay`.

use std::path::PathBuf;

use offhand_core::error::Error;

use super::{Cli, invalid, unexpected};

#[derive(Debug, Default, PartialEq, Eq)]
pub struct ReplayArgs {
    /// The timing log to read.
    pub file: PathBuf,
    pub json: bool,
}

pub(super) fn parse(args: impl Iterator<Item = String>) -> Result<Cli, Error> {
    let (mut parsed, mut file) = (ReplayArgs::default(), None);
    for arg in args {
        match arg.as_str() {
            "--help" | "-h" => return Ok(Cli::Help),
            "--json" => parsed.json = true,
            option if option.starts_with("--") => return Err(unexpected(option)),
            _ if file.is_none() => file = Some(PathBuf::from(arg)),
            other => return Err(unexpected(other)),
        }
    }
    let missing = || invalid("replay needs the timing log to read".to_owned());
    parsed.file = file.ok_or_else(missing)?;
    Ok(Cli::Replay(parsed))
}
