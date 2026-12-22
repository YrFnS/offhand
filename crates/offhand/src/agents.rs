//! The agents at work on this computer: how a session of this process gets
//! into the list, and `offhand agents` and `offhand stop`, which read it
//! and stop them from outside.

use std::fs::DirBuilder;
use std::path::Path;

use offhand_core::agents::{Entry, Named, Seat, list, stop};
use offhand_core::config::Config;
use offhand_core::desktop::Desktop;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::modes::Mode;
use offhand_core::text::printable;
use serde_json::{Value, json};

use crate::args::{ListArgs, StopArgs};
use crate::config_file;
use crate::window_form::quote;

/// Makes the folder of the list, for nobody but the person. On Windows
/// what is made in the home folder is theirs alone already.
fn make(folder: &Path) -> Result<(), Error> {
    let mut builder = DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(folder).map_err(|error| {
        Error::new(
            ErrorCode::Io,
            format!("making the folder {}: {error}", folder.display()),
        )
    })
}

/// Puts a session of this process in the list, for as long as the place it
/// returns lasts. An error is no reason not to work: see `join_or_say`.
pub fn join(config: &Config, client: &str, mode: Mode, desktop: Desktop) -> Result<Seat, Error> {
    let folder = config.agents.whole()?;
    make(folder)?;
    Seat::join(folder, client, mode, desktop)
}

/// `join`, for a command: without a place the session works all the same,
/// and the person is told on standard error what that means. A dry run
/// acts on nothing, so it is no agent and has none.
pub fn join_or_say(config: &Config, client: &str, mode: Mode, desktop: Desktop) -> Option<Seat> {
    let joined = match mode {
        Mode::DryRun => return None,
        Mode::Background | Mode::Drive => join(config, client, mode, desktop),
    };
    joined
        .inspect_err(|error| {
            eprintln!(
                "offhand: other agents cannot see this one, and `offhand stop` cannot stop it: {}",
                printable(&error.message)
            );
        })
        .ok()
}

/// `offhand agents`: one line for each, and the JSON a program that shows
/// them is built on.
pub fn show(args: &ListArgs) -> Result<(String, Value), Error> {
    let config = config_file::load(args.config.as_deref())?;
    let agents = list(config.agents.whole()?)?;
    let mut text: String = agents.iter().map(line).collect();
    if agents.is_empty() {
        text.push_str("no agent is at work\n");
    }
    let agents: Vec<Value> = agents.iter().map(json).collect();
    Ok((text, json!({ "agents": agents })))
}

/// `offhand stop <number>` and `offhand stop --all`.
pub fn halt(args: &StopArgs) -> Result<(String, Value), Error> {
    let config = config_file::load(args.config.as_deref())?;
    let stopped = stop(config.agents.whole()?, args.number)?;
    let mut text: String = stopped
        .iter()
        .map(|agent| {
            let client = quote(&agent.client, usize::MAX);
            format!("stopped agent {} {client}\n", agent.number)
        })
        .collect();
    if stopped.is_empty() {
        text.push_str("no agent is at work\n");
    }
    let numbers: Vec<u32> = stopped.iter().map(|agent| agent.number).collect();
    Ok((text, json!({ "stopped": numbers })))
}

/// `2 "claude-code" working background own pid 1234 window "app" "title"`.
/// A client names itself and a window its title, so each is quoted.
fn line(agent: &Entry) -> String {
    let window = agent.window.as_ref().map_or_else(
        || "none".to_owned(),
        |Named { app, title }| format!("{} {}", quote(app, usize::MAX), quote(title, usize::MAX)),
    );
    format!(
        "{} {} {} {} {} pid {} window {window}\n",
        agent.number,
        quote(&agent.client, usize::MAX),
        agent.state.as_str(),
        agent.mode.as_str(),
        agent.desktop.as_str(),
        agent.process,
    )
}

/// The names here are a contract. `started` is in seconds since 1970, UTC.
fn json(agent: &Entry) -> Value {
    let window = agent.window.as_ref();
    json!({
        "number": agent.number,
        "process": agent.process,
        "client": agent.client,
        "mode": agent.mode.as_str(),
        "desktop": agent.desktop.as_str(),
        "window": window.map(|Named { app, title }| json!({ "app": app, "title": title })),
        "state": agent.state.as_str(),
        "started": agent.started,
    })
}
