//! The arguments of `offhand mcp`.

use std::path::PathBuf;

use offhand_core::desktop::Desktops;
use offhand_core::error::Error;
use offhand_core::modes::Mode;

use super::{Cli, invalid, unexpected, value};

#[derive(Debug, Default, PartialEq, Eq)]
pub struct McpArgs {
    /// How the server's one session acts, for its whole life.
    pub mode: Option<Mode>,
    pub config: Option<PathBuf>,
    /// Print the entry each harness needs to start this server, and stop.
    pub print_config: bool,
    /// Serve only the tools that change nothing.
    pub read_only: bool,
    /// The port of this computer to serve on in place of standard input and
    /// output, 0 for any that is free.
    pub http: Option<u16>,
}

pub(super) fn parse(mut args: impl Iterator<Item = String>) -> Result<Cli, Error> {
    let (mut parsed, mut desktop, mut no_watch) = (McpArgs::default(), None, false);
    let mut both = false;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--help" | "-h" => return Ok(Cli::Help),
            "--no-watch" => no_watch = true,
            "--mode" => parsed.mode = Some(value(&mut args, "--mode")?.parse()?),
            "--desktop" => {
                let named = value(&mut args, "--desktop")?;
                both = named == Desktops::Both.as_str();
                desktop = if both { None } else { Some(named.parse()?) };
            }
            "--config" => parsed.config = Some(PathBuf::from(value(&mut args, "--config")?)),
            "--print-config" => parsed.print_config = true,
            "--read-only" => parsed.read_only = true,
            "--http" => {
                let port = value(&mut args, "--http")?;
                let digits = port.bytes().all(|c| c.is_ascii_digit());
                let read = port.parse().ok().filter(|_| digits);
                parsed.http = Some(read.ok_or_else(|| {
                    invalid(format!("--http needs a port from 0 to 65535, not `{port}`"))
                })?);
            }
            other => return Err(unexpected(other)),
        }
    }
    if parsed.print_config && parsed.http.is_some() {
        return Err(invalid(
            "--print-config prints entries that start a server over standard input and output, so \
             it does not go with --http"
                .to_owned(),
        ));
    }
    let acts = match parsed.mode {
        Some(mode @ (Mode::Guide | Mode::Background | Mode::Auto | Mode::Drive)) => Some(mode),
        Some(Mode::DryRun) | None => None,
    };
    if let (true, Some(mode)) = (parsed.read_only, acts) {
        return Err(invalid(format!(
            "--read-only serves only the tools that change nothing, so it does not go with \
             --mode {}; leave --mode out",
            mode.as_str()
        )));
    }
    Ok(match desktop {
        _ if both => Cli::McpBoth(no_watch, parsed),
        _ if no_watch => Cli::McpNoWatch(desktop, parsed),
        Some(desktop) => Cli::McpOn(desktop, parsed),
        None => Cli::Mcp(parsed),
    })
}
