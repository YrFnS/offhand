//! The arguments of `offhand key`.

use std::path::PathBuf;

use offhand_core::error::Error;

use super::{Cli, invalid, unexpected, value};

/// What is done with the key of a service. That a key is never an argument is
/// why there is no option for one: arguments are in the history of a shell
/// and in the list of processes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyTask {
    Set,
    Remove,
}

#[derive(Debug, PartialEq, Eq)]
pub struct KeyArgs {
    pub task: KeyTask,
    /// The service or the host the key is for. None means the endpoint of the
    /// config file.
    pub of: Option<String>,
    pub config: Option<PathBuf>,
    pub json: bool,
}

pub(super) fn parse(mut args: impl Iterator<Item = String>) -> Result<Cli, Error> {
    let task = match args.next().as_deref() {
        Some("--help" | "-h") => return Ok(Cli::Help),
        Some("set") => KeyTask::Set,
        Some("remove") => KeyTask::Remove,
        Some(_) | None => {
            return Err(invalid(
                "key needs `set` or `remove`, as in `offhand key set openai`".to_owned(),
            ));
        }
    };
    let (mut of, mut config, mut json) = (None, None, false);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--help" | "-h" => return Ok(Cli::Help),
            "--json" => json = true,
            "--config" => config = Some(PathBuf::from(value(&mut args, "--config")?)),
            // As in `--key=...`: what follows the `=` may be the key.
            option if option.starts_with("--") => {
                return Err(unexpected(option.split('=').next().unwrap_or(option)));
            }
            _ if of.is_none() => of = Some(arg),
            // It may be the key itself, so the error does not repeat it.
            _ => {
                return Err(invalid(
                    "key takes one service or host, and never the key: offhand asks for that"
                        .to_owned(),
                ));
            }
        }
    }
    Ok(Cli::Key(KeyArgs {
        task,
        of,
        config,
        json,
    }))
}
