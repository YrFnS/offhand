//! `offhand mcp`: the tools `observe`, `act`, `status`, `stop`, `resume` and
//! `unpause`, served to an agent's harness over standard input and output. One
//! process holds one session: one mode, and one window at a time (see
//! `holder::several`). With `--desktop both` it holds two, one for each
//! desktop (see `both`). With `--http` it is served to a client on this
//! computer over HTTP (see `http`). With `--read-only` it serves `observe` and `status`
//! alone.

mod both;
mod fit;
pub mod holder;
mod http;
mod lines;
mod modern;
mod picture;
pub mod print_config;
pub mod protocol;
mod read_only;
mod tools;
mod unpause;

#[cfg(test)]
mod act_screen_tests;
#[cfg(test)]
mod both_auto_tests;
#[cfg(test)]
mod both_desk;
#[cfg(test)]
mod both_silent_tests;
#[cfg(test)]
mod both_start_tests;
#[cfg(test)]
mod both_stop_tests;
#[cfg(test)]
mod both_tests;
#[cfg(test)]
mod fit_tests;
#[cfg(test)]
mod holder_listed_tests;
#[cfg(test)]
mod holder_tests;
#[cfg(test)]
mod modern_tests;
#[cfg(test)]
mod picture_line_tests;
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
pub mod test_client;
#[cfg(test)]
mod tools_tests;
#[cfg(test)]
mod unpause_tests;
#[cfg(test)]
mod window_tests;

use std::io::{self, BufRead, Write};

use offhand_core::config::Config;
use offhand_core::desktop::{Desktop, Desktops};
use offhand_core::error::{Error, ErrorCode};
use offhand_core::modes::Mode;
use offhand_core::platform::Platform;

use crate::args::McpArgs;
use crate::{agents, config_file, this_os};

/// Serves until standard input closes, or with `--http` until its client ends
/// the session. Standard output carries protocol messages and nothing else. With `--print-config` it serves nothing and
/// prints the harness entries instead. `desktop` is what `--desktop` named,
/// if it named anything, and `no_watch` is `--no-watch`: a session on the
/// agent's own desktop is shown to the person from its first `open` for as
/// long as the server lasts, unless that or the config says not to.
pub fn run(args: &McpArgs, desktop: Option<Desktops>, no_watch: bool) -> Result<(), Error> {
    if args.print_config {
        return print_config::run(args, desktop, no_watch);
    }
    let config = config_file::load(args.config.as_deref())?;
    let serve = |input: &mut dyn BufRead, output: &mut (dyn Write + Send)| {
        serve_over(args, desktop, no_watch, config.clone(), (input, output))
    };
    match args.http {
        Some(port) => http::serve(port, &config, serve),
        None => serve(&mut io::stdin().lock(), &mut io::stdout()),
    }
}

/// Serves over `input` and `output` until `input` ends, on what `desktop`
/// names or else the config, with the platform of this system.
pub fn serve_over(
    args: &McpArgs,
    desktop: Option<Desktops>,
    no_watch: bool,
    mut config: Config,
    (input, output): (&mut dyn BufRead, &mut (dyn Write + Send)),
) -> Result<(), Error> {
    let make =
        |config: &Config, desktop| this_os::watched_from_first_open(config, desktop, no_watch);
    let mode = args.mode.unwrap_or(config.default_mode);
    let desktop = named(desktop, &mut config);
    if on_both(args, mode, desktop, &config) {
        return both::serve(mode, &config, (input, output), make);
    }
    let io = (input, output as _);
    serve_session(args, desktop, &config, io, make, this_os::person_has)
}

/// The one desktop that `--desktop` named, if it named one. `both` is put
/// where the setting is, and read from there from here on.
const fn named(desktop: Option<Desktops>, config: &mut Config) -> Option<Desktop> {
    match desktop {
        None => None,
        Some(Desktops::Person) => Some(Desktop::Person),
        Some(Desktops::Own) => Some(Desktop::Own),
        Some(Desktops::Both) => {
            config.default_desktop = Desktops::Both;
            None
        }
    }
}

/// Whether a server started so has a session on each desktop. One that acts
/// on nothing reads the person's alone, whichever was asked for, and says
/// so (see `Desktop::set_aside`).
fn on_both(args: &McpArgs, mode: Mode, desktop: Option<Desktop>, config: &Config) -> bool {
    let acts = !args.read_only && !matches!(mode, Mode::DryRun | Mode::Guide);
    acts && desktop.is_none() && config.default_desktop == Desktops::Both
}

/// Serves one session over `input` and `output` until `input` ends. `make`
/// gives the platform for the desktop the session really has and says
/// whether the person is shown the agent's own:
/// `this_os::watched_from_first_open`, or a test's. What it says is told to
/// the session, for `status` to say. `person_has` says whether the person
/// has a window of an app: `this_os::person_has`, or a test's.
fn serve_session(
    args: &McpArgs,
    desktop: Option<Desktop>,
    config: &Config,
    (input, output): (&mut dyn BufRead, &mut dyn Write),
    make: impl FnOnce(&Config, Desktop) -> both::Made,
    person_has: impl Fn(&Config, &str) -> bool + 'static,
) -> Result<(), Error> {
    let mode = args.mode.unwrap_or(config.default_mode);
    let mut holder = holder::Holder::new(mode, config)?;
    if args.read_only {
        holder = holder.read_only();
    }
    // The desktop of the mode the session really has: a read-only one is
    // a dry run, which no choice of desktop changes.
    let settings = config.clone();
    let mut holder = holder
        .on_desktop(desktop, config.default_desktop)?
        .that_knows(move |app| person_has(&settings, app));
    // With no platform the server still answers the protocol, and the
    // tools that need the screen say why they cannot have it.
    let mut platform = make(config, holder.desktop()).map(|(platform, shown)| {
        holder.shown(shown);
        platform
    });
    // An agent of the list from here on, where it can act at all.
    let seat = platform
        .is_ok()
        .then(|| agents::seat(config, "mcp", holder.mode(), holder.desktop()));
    let mut holder = holder.placed(seat.flatten());
    let platform: Result<&mut dyn Platform, &Error> = match &mut platform {
        Ok(platform) => Ok(platform.as_mut()),
        Err(error) => Err(error),
    };
    protocol::serve(input, output, platform, &mut holder)
        .map_err(|error| Error::new(ErrorCode::Io, format!("serving MCP: {error}")))
}
