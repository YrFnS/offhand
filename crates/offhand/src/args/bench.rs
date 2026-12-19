//! The arguments of `offhand bench`.

use std::path::PathBuf;

use offhand_core::error::Error;

use super::values::{handle, runs};
use super::{Cli, Pick, pick, unexpected, value};

#[derive(Debug, Default, PartialEq, Eq)]
pub struct BenchArgs {
    /// The window to measure.
    pub pick: Pick,
    /// How many times each step is measured: one at least.
    pub runs: u32,
    pub config: Option<PathBuf>,
    pub json: bool,
}

pub(super) fn parse(mut args: impl Iterator<Item = String>) -> Result<Cli, Error> {
    let mut parsed = BenchArgs {
        runs: crate::bench::DEFAULT_RUNS,
        ..BenchArgs::default()
    };
    while let Some(arg) = args.next() {
        let option = arg.as_str();
        match option {
            "--help" | "-h" => return Ok(Cli::Help),
            "--json" => parsed.json = true,
            "--config" => parsed.config = Some(PathBuf::from(value(&mut args, option)?)),
            "--window" => {
                let handle = handle(&value(&mut args, option)?)?;
                pick(&mut parsed.pick, Pick::Handle(handle))?;
            }
            "--app" => pick(&mut parsed.pick, Pick::App(value(&mut args, option)?))?,
            "--title" => pick(&mut parsed.pick, Pick::Title(value(&mut args, option)?))?,
            "--runs" => parsed.runs = runs(&value(&mut args, option)?)?,
            other => return Err(unexpected(other)),
        }
    }
    Ok(Cli::Bench(parsed))
}
