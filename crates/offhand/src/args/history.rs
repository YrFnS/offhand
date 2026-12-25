//! The arguments of `offhand history`.

use std::path::PathBuf;

use offhand_core::error::Error;

use super::{Cli, unexpected, value};

#[derive(Debug, Default, PartialEq, Eq)]
pub struct HistoryArgs {
    /// Whether the list is deleted, and not printed.
    pub delete: bool,
    pub config: Option<PathBuf>,
    pub json: bool,
}

pub(super) fn parse(mut args: impl Iterator<Item = String>) -> Result<Cli, Error> {
    let mut parsed = HistoryArgs::default();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--help" | "-h" => return Ok(Cli::Help),
            "--json" => parsed.json = true,
            "--delete" => parsed.delete = true,
            "--config" => parsed.config = Some(PathBuf::from(value(&mut args, "--config")?)),
            other => return Err(unexpected(other)),
        }
    }
    Ok(Cli::History(parsed))
}
