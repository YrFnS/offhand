//! The agents at work on this computer: how a session of this process gets
//! into the list, and `offhand agents` and `offhand stop`, which read it
//! and stop them from outside.

use std::fs::{DirBuilder, OpenOptions};
use std::path::{Path, PathBuf};

use offhand_core::agents::{Agent, Files, Named, Seat, State, list, stop, stop_one};
use offhand_core::config::{Agents, Apps, Config};
use offhand_core::desktop::Desktops;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::modes::Mode;
use serde_json::{Value, json};

use crate::args::{ListArgs, StopArgs};
use crate::config_file::{self, Broken};
use crate::envelope;
use crate::window_form::quote;

/// What stands for an app that the `[apps]` settings keep from the agent,
/// which may be who asks.
pub const KEPT_OUT: &str = "(kept out by [apps])";

/// Makes the folder of the list, for nobody but the person. On Windows
/// what is made in the home folder is theirs alone already.
pub fn make(folder: &Path) -> Result<(), Error> {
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

/// Fails when others than the person can write to `folder`: a
/// folder that was there before is as whoever made it left it. One that is
/// not there holds nothing to trust. On Windows what is in the home folder
/// is the person's alone already.
#[cfg(unix)]
fn trusted(folder: &Path) -> Result<(), Error> {
    let of = match std::fs::metadata(folder) {
        Ok(of) => of,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => {
            return Err(Error::new(
                ErrorCode::Io,
                format!("reading the rights of {}: {error}", folder.display()),
            ));
        }
    };
    if std::os::unix::fs::MetadataExt::mode(&of) & 0o022 == 0 {
        return Ok(());
    }
    Err(Error::new(
        ErrorCode::Refused,
        format!(
            "others can write to the folder {}, so what it says of agents is not to be trusted; \
             `chmod go-w` on it ends that",
            folder.display()
        ),
    ))
}

/// The list in `folder`. A file made in it is the person's alone, whatever
/// their umask.
fn opened(folder: &Path) -> Result<Files, Error> {
    #[cfg(unix)]
    trusted(folder)?;
    #[cfg_attr(not(unix), expect(unused_mut, reason = "only Unix has more to say"))]
    let mut made = OpenOptions::new();
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut made, 0o600);
    Ok(Files::new(folder.to_path_buf(), made))
}

/// The list the settings name, whose folder is made when it is not there.
fn joined(agents: &Agents) -> Result<Files, Error> {
    let folder = agents.whole()?;
    make(folder)?;
    opened(folder)
}

/// A session of this process as one agent of the list. One that cannot get
/// into it runs no line that acts, and tries again before each that would
/// (see `Seat::working`). A dry run acts on nothing, so it is no agent.
pub fn seat(
    config: &Config,
    client: &str,
    mode: Mode,
    desktop: impl Into<Desktops>,
) -> Option<Seat> {
    match mode {
        Mode::DryRun => None,
        Mode::Guide | Mode::Background | Mode::Auto | Mode::Drive => {
            let agents = config.agents.clone();
            Some(Seat::new(client, mode, desktop, move || joined(&agents)))
        }
    }
}

/// The list a command reads, and what to tell of the config file when that
/// has an error.
struct Found {
    files: Files,
    folder: PathBuf,
    broken: Option<Broken>,
}

/// The list the config file names, also when that file has an error in it.
fn found(config: Option<&Path>) -> Result<Found, Error> {
    let (agents, broken) = config_file::agents(config)?;
    Ok(Found {
        files: opened(agents.whole()?)?,
        folder: agents.folder,
        broken,
    })
}

impl Found {
    fn warning(&self) -> Option<String> {
        let Broken {
            error,
            names_folder,
        } = self.broken.as_ref()?;
        Some(if *names_folder {
            format!(
                "the config file has an error, and only agents.folder was read from it: {error}"
            )
        } else {
            format!(
                "the config file has an error, so this is the list in the default folder, {}; for \
                 agents with another agents.folder give --config a file that names it ({error})",
                self.folder.display()
            )
        })
    }

    /// `done`, with the warning beside it. When nobody was found and the
    /// folder may be the wrong one, that is an error: it does not mean that
    /// nobody is at work. Text goes to standard error, so that what a
    /// command prints is the list and nothing else.
    fn say(
        &self,
        json: bool,
        done: Result<(String, Value), Error>,
        nobody: bool,
    ) -> Result<(String, Value), Error> {
        let Some(warning) = self.warning() else {
            return done;
        };
        let unsure = !self
            .broken
            .as_ref()
            .is_some_and(|broken| broken.names_folder);
        match done {
            Ok(_) if nobody && unsure => Err(Error::new(
                ErrorCode::InvalidConfig,
                format!("no agent was found, but {warning}"),
            )),
            Ok((text, mut data)) => {
                if json {
                    data["warning"] = warning.into();
                } else {
                    envelope::warn(&warning);
                }
                Ok((text, data))
            }
            Err(error) if unsure => Err(Error::new(error.code, format!("{error}; {warning}"))),
            Err(error) => Err(error),
        }
    }
}

/// `offhand agents`: one line for each, and the JSON a program that shows
/// them is built on.
pub fn show(args: &ListArgs) -> Result<(String, Value), Error> {
    let found = found(args.config.as_deref())?;
    let mut agents = list(&found.files)?;
    // Another agent's settings may let it have an app that these keep out.
    let apps =
        config_file::load(args.config.as_deref()).map_or_else(|_| Apps::default(), |c| c.apps);
    let windows = (agents.iter_mut().filter_map(|agent| agent.says.as_mut()))
        .flat_map(|says| says.window.iter_mut().chain(&mut says.other_windows));
    for window in windows.filter(|window| !apps.shows(&window.app)) {
        window.app = KEPT_OUT.to_owned();
        window.title.clear();
    }
    let mut text: String = agents.iter().map(line).collect();
    if agents.is_empty() {
        text.push_str("no agent is at work\n");
    }
    let nobody = agents.is_empty();
    let agents: Vec<Value> = agents.iter().map(json).collect();
    found.say(args.json, Ok((text, json!({ "agents": agents }))), nobody)
}

/// `offhand stop <number>`, with or without `--id`, and `offhand stop --all`.
pub fn halt(args: &StopArgs) -> Result<(String, Value), Error> {
    let found = found(args.config.as_deref())?;
    let stopped = match (args.number, &args.id) {
        (Some(number), Some(id)) => stop_one(&found.files, number, id),
        (number, _) => stop(&found.files, number),
    };
    let stopped = match stopped {
        Ok(stopped) => stopped,
        Err(error) => return found.say(args.json, Err(error), false),
    };
    let mut text: String = stopped
        .iter()
        .map(|agent| {
            let client = agent
                .says
                .as_ref()
                .map(|says| quote(&says.client, usize::MAX));
            let client = client.map_or_else(String::new, |client| format!(" {client}"));
            format!("stopped agent {}{client}\n", agent.number)
        })
        .collect();
    if stopped.is_empty() {
        text.push_str("no agent is at work\n");
    }
    let numbers: Vec<u32> = stopped.iter().map(|agent| agent.number).collect();
    let done = Ok((text, json!({ "stopped": numbers })));
    found.say(args.json, done, stopped.is_empty())
}

/// `2 "claude-code" working background own pid 1234 window "app" "title"
/// claimed`, the current one of its windows, and for each other one more
/// `window` with its names. `claimed` is there when this agent works that
/// window and every other is kept off it. A client names itself and a window its title, so each is
/// quoted. An agent of which only the number is known is `2 unknown`, and
/// why.
fn line(agent: &Agent) -> String {
    let state = agent.state.map_or("unknown", State::as_str);
    let Some(says) = &agent.says else {
        return format!(
            "{} {state}: a process has this number, and what it says of itself cannot be read\n",
            agent.number
        );
    };
    let named = |window: &Named| {
        let [app, title] = [&window.app, &window.title].map(|text| quote(text, usize::MAX));
        let claimed = if window.claimed { " claimed" } else { "" };
        format!("{app} {title}{claimed}")
    };
    let window = (says.window.as_ref()).map_or_else(|| "none".to_owned(), named);
    let others = says.other_windows.iter();
    let others: String = others
        .map(|other| format!(" window {}", named(other)))
        .collect();
    format!(
        "{} {} {state} {} {} pid {} window {window}{others}\n",
        agent.number,
        quote(&says.client, usize::MAX),
        says.mode.as_str(),
        says.desktop.as_str(),
        says.process,
    )
}

/// The names here are a contract. `started` is in seconds since 1970, UTC.
/// `id` is what `offhand stop --id` takes. Of an agent that says nothing of
/// itself all but the number and, as a rule, the id is null. `window` is
/// the current one, and only an agent with more has `other_windows`. One that
/// the agent holds the claim on has `claimed`, which is then true.
fn json(agent: &Agent) -> Value {
    let says = agent.says.as_ref();
    let named = |window: &Named| {
        let mut data = json!({ "app": window.app, "title": window.title });
        if window.claimed {
            data["claimed"] = true.into();
        }
        data
    };
    let window = says.and_then(|says| says.window.as_ref());
    let mut data = json!({
        "number": agent.number,
        "id": agent.id(),
        "process": says.map(|says| says.process),
        "client": says.map(|says| &says.client),
        "mode": says.map(|says| says.mode.as_str()),
        "desktop": says.map(|says| says.desktop.as_str()),
        "window": window.map(named),
        "state": agent.state.map(State::as_str),
        "started": says.map(|says| says.started),
    });
    let others = says.map_or_else(Vec::new, |says| {
        says.other_windows.iter().map(named).collect()
    });
    if !others.is_empty() {
        data["other_windows"] = others.into();
    }
    data
}
