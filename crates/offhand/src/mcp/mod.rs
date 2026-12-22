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
mod holder_listed_tests;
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
mod serve_tests;
#[cfg(test)]
mod test_client;
#[cfg(test)]
mod tools_tests;
#[cfg(test)]
mod unpause_tests;
#[cfg(test)]
mod window_tests;

use std::io::{self, BufRead, Write};

use offhand_core::config::Config;
use offhand_core::desktop::{Desktop, Shown};
use offhand_core::error::{Error, ErrorCode};
use offhand_core::modes::Mode;
use offhand_core::platform::Platform;

use self::holder::Place;
use crate::args::McpArgs;
use crate::{agents, config_file, this_os};

/// Serves until standard input closes. Standard output carries protocol
/// messages and nothing else. With `--print-config` it serves nothing and
/// prints the harness entries instead. `desktop` is the one `--desktop`
/// named, if it named one, and `no_watch` is `--no-watch`: a session on the
/// agent's own desktop is shown to the person from its first `open` for as
/// long as the server lasts, unless that or the config says not to.
pub fn run(args: &McpArgs, desktop: Option<Desktop>, no_watch: bool) -> Result<(), Error> {
    if args.print_config {
        return print_config::run(args, desktop, no_watch);
    }
    let config = config_file::load(args.config.as_deref())?;
    let (input, output) = (&mut io::stdin().lock(), &mut io::stdout().lock());
    serve_session(
        args,
        desktop,
        &config,
        (input, output),
        |config, desktop| this_os::watched_from_first_open(config, desktop, no_watch),
    )
}

/// Serves one session over `input` and `output` until `input` ends. `make`
/// gives the platform for the desktop the session really has and says
/// whether the person is shown the agent's own:
/// `this_os::watched_from_first_open`, or a test's. What it says is told to
/// the session, for `status` to say.
fn serve_session(
    args: &McpArgs,
    desktop: Option<Desktop>,
    config: &Config,
    (input, output): (&mut dyn BufRead, &mut dyn Write),
    make: impl FnOnce(&Config, Desktop) -> Result<(Box<dyn Platform>, Option<Shown>), Error>,
) -> Result<(), Error> {
    let mode = args.mode.unwrap_or(config.default_mode);
    let mut holder = holder::Holder::new(mode, config)?;
    if args.read_only {
        holder = holder.read_only();
    }
    // The desktop of the mode the session really has: a read-only one is
    // a dry run, which no choice of desktop changes.
    let mut holder = holder.on_desktop(desktop, config.default_desktop)?;
    // With no platform the server still answers the protocol, and the
    // tools that need the screen say why they cannot have it.
    let mut platform = make(config, holder.desktop()).map(|(platform, shown)| {
        holder.shown(shown);
        platform
    });
    // An agent of the list from here on, where it can act at all.
    let place = match (holder.mode(), &platform) {
        (Mode::DryRun, _) | (Mode::Background | Mode::Drive, Err(_)) => Place::None,
        (mode @ (Mode::Background | Mode::Drive), Ok(_)) => {
            agents::join(config, "mcp", mode, holder.desktop())
                .map_or_else(Place::Unlisted, Place::Seat)
        }
    };
    let mut holder = holder.placed(place);
    let platform: Result<&mut dyn Platform, &Error> = match &mut platform {
        Ok(platform) => Ok(platform.as_mut()),
        Err(error) => Err(error),
    };
    protocol::serve(input, output, platform, &mut holder)
        .map_err(|error| Error::new(ErrorCode::Io, format!("serving MCP: {error}")))
}
