//! `offhand mcp`: the tools `observe`, `act`, `status`, `stop`, `resume` and
//! `unpause`, served to an agent's harness over standard input and output. One
//! process holds one session: one window, one mode. With `--read-only` it
//! serves `observe` and `status` alone.

mod holder;
mod modern;
mod picture;
mod print_config;
mod protocol;
mod read_only;
mod tools;
mod unpause;

#[cfg(test)]
mod act_screen_tests;
#[cfg(test)]
mod holder_tests;
#[cfg(test)]
mod modern_tests;
#[cfg(test)]
mod picture_tests;
#[cfg(test)]
mod point_tests;
#[cfg(test)]
mod print_config_tests;
#[cfg(test)]
mod protocol_tests;
#[cfg(test)]
mod read_only_tests;
#[cfg(test)]
mod test_client;
#[cfg(test)]
mod tools_tests;
#[cfg(test)]
mod unpause_tests;

use std::io;

use offhand_core::desktop::Desktop;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::Platform;

use crate::args::McpArgs;
use crate::{config_file, this_os};

/// Serves until standard input closes. Standard output carries protocol
/// messages and nothing else. With `--print-config` it serves nothing and
/// prints the harness entries instead. `desktop` is the one `--desktop`
/// named, if it named one.
pub fn run(args: &McpArgs, desktop: Option<Desktop>) -> Result<(), Error> {
    if args.print_config {
        return print_config::run(args, desktop);
    }
    let config = config_file::load(args.config.as_deref())?;
    let mode = args.mode.unwrap_or(config.default_mode);
    let mut holder = holder::Holder::new(mode, &config)?;
    if args.read_only {
        holder = holder.read_only();
    }
    // The desktop of the mode the session really has: a read-only one is
    // a dry run, which no choice of desktop changes.
    let desktop = Desktop::of_run(desktop, config.default_desktop, holder.mode())?;
    let mut holder = holder.on_desktop(desktop)?;
    // With no platform the server still answers the protocol, and the
    // tools that need the screen say why they cannot have it.
    let mut platform = this_os::platform(&config, holder.desktop());
    let platform: Result<&mut dyn Platform, &Error> = match &mut platform {
        Ok(platform) => Ok(platform.as_mut()),
        Err(error) => Err(error),
    };
    protocol::serve(
        &mut io::stdin().lock(),
        &mut io::stdout().lock(),
        platform,
        &mut holder,
    )
    .map_err(|error| Error::new(ErrorCode::Io, format!("serving MCP: {error}")))
}
