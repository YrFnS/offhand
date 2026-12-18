//! `offhand mcp`: the tools `observe`, `act`, `status`, `stop` and `resume`,
//! served to an agent's harness over standard input and output. One
//! process holds one session: one window, one mode.

mod holder;
mod modern;
mod print_config;
mod protocol;
mod tools;

#[cfg(test)]
mod holder_tests;
#[cfg(test)]
mod modern_tests;
#[cfg(test)]
mod print_config_tests;
#[cfg(test)]
mod protocol_tests;
#[cfg(test)]
mod test_client;
#[cfg(test)]
mod tools_tests;

use std::io;
use std::time::Duration;

use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::Platform;

use crate::args::McpArgs;
use crate::{config_file, this_os};

/// Serves until standard input closes. Standard output carries protocol
/// messages and nothing else. With `--print-config` it serves nothing and
/// prints the harness entries instead.
pub fn run(args: &McpArgs) -> Result<(), Error> {
    if args.print_config {
        return print_config::run(args);
    }
    let config = config_file::load(args.config.as_deref())?;
    let mode = args.mode.unwrap_or(config.default_mode);
    let mut holder = holder::Holder::new(mode, &config)?;
    let request = Duration::from_millis(u64::from(config.limits.request_millis));
    // With no platform the server still answers the protocol, and the
    // tools that need the screen say why they cannot have it.
    let mut platform = this_os::platform(request);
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
