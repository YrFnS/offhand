//! The arguments of `offhand allow`.

use std::path::PathBuf;

use offhand_core::config::SEND_MINUTES_MOST;
use offhand_core::error::Error;

use super::{Cli, Pick, handle, invalid, pick, unexpected, value};

#[derive(Debug, Default, PartialEq, Eq)]
pub struct AllowArgs {
    /// The window whose Send it is about.
    pub pick: Pick,
    /// How long the yes lasts, from 1 to `SEND_MINUTES_MOST`.
    pub minutes: u32,
    pub config: Option<PathBuf>,
    pub json: bool,
}

pub(super) fn parse(mut args: impl Iterator<Item = String>) -> Result<Cli, Error> {
    let mut parsed = AllowArgs::default();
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
            "--minutes" => {
                let given = value(&mut args, option)?;
                let minutes = given.parse().ok();
                let minutes = minutes.filter(|minutes| (1..=SEND_MINUTES_MOST).contains(minutes));
                parsed.minutes = minutes.ok_or_else(|| {
                    invalid(format!(
                        "--minutes takes a number from 1 to {SEND_MINUTES_MOST}, not `{given}`"
                    ))
                })?;
            }
            other => return Err(unexpected(other)),
        }
    }
    // The window in front would be the terminal this is typed in.
    if parsed.pick == Pick::Keyboard || parsed.minutes == 0 {
        return Err(invalid(
            "allow needs a window, by --app, --title or --window, and --minutes".to_owned(),
        ));
    }
    Ok(Cli::Allow(parsed))
}
