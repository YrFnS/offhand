//! The arguments of `offhand setup`.

use std::path::PathBuf;

use offhand_core::error::Error;
use offhand_core::modes::Mode;

use super::{Cli, unexpected, value};

#[derive(Debug, Default, PartialEq, Eq)]
pub struct SetupArgs {
    /// The mode of the server a harness starts. None means background.
    pub mode: Option<Mode>,
    pub config: Option<PathBuf>,
}

pub(super) fn parse(mut args: impl Iterator<Item = String>) -> Result<Cli, Error> {
    let mut parsed = SetupArgs::default();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--help" | "-h" => return Ok(Cli::Help),
            "--mode" => parsed.mode = Some(value(&mut args, "--mode")?.parse()?),
            "--config" => parsed.config = Some(PathBuf::from(value(&mut args, "--config")?)),
            other => return Err(unexpected(other)),
        }
    }
    Ok(Cli::Setup(parsed))
}
