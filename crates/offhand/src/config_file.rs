//! Finds and reads the config file.

use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use offhand_core::config::{Agents, Config};
use offhand_core::error::{Error, ErrorCode};

/// Loads `explicit` when given. Otherwise loads the file in the OS config
/// folder, or the defaults when that file does not exist. Either way the
/// folder of the browser's profile is made whole from offhand's own data
/// folder (see `Browser::settle`), and that of the list of agents from
/// `shared_folder`. Neither is read here: a start of the browser judges
/// what its folder holds.
pub fn load(explicit: Option<&Path>) -> Result<Config, Error> {
    let Some(path) = used(explicit) else {
        let mut config = Config::default();
        settle(&mut config);
        // It may be written while a run lasts.
        config.watch.file = default_path();
        return Ok(config);
    };
    let text = fs::read_to_string(&path).map_err(|error| {
        Error::new(
            ErrorCode::InvalidConfig,
            format!("{}: {error}", path.display()),
        )
    })?;
    let mut config = Config::from_toml(&text).map_err(|error| error.context(path.display()))?;
    config.watch.file = Some(path.clone());
    settle(&mut config);
    // A relative key file is one beside the config file.
    let folder = path.parent().unwrap_or(Path::new(""));
    if !config.harness.key_file.as_os_str().is_empty() {
        config.harness.key_file = folder.join(&config.harness.key_file);
    }
    Ok(config)
}

/// The error of a config file that was read for the folder of the agents
/// alone (see `agents`).
pub struct Broken {
    pub error: Error,
    /// The file names the folder, or leaves it at its default. When it does
    /// not say so much, the folder is the default and may not be the one
    /// that agents share.
    pub names_folder: bool,
}

/// The `[agents]` settings, also of a config file that `load` refuses: a
/// person who stops an agent must not have to mend that file first. A file
/// that was named and is not there is an error as in `load`.
pub fn agents(explicit: Option<&Path>) -> Result<(Agents, Option<Broken>), Error> {
    let error = match load(explicit) {
        Ok(config) => return Ok((config.agents, None)),
        Err(error) => error,
    };
    let named = match used(explicit).map(fs::read_to_string) {
        Some(Ok(text)) => Config::agents_in(&text),
        Some(Err(why)) if why.kind() == io::ErrorKind::NotFound => return Err(error),
        Some(Err(_)) | None => None,
    };
    let names_folder = named.is_some();
    let mut agents = named.unwrap_or_default();
    agents.settle(shared_folder().as_deref());
    Ok((
        agents,
        Some(Broken {
            error,
            names_folder,
        }),
    ))
}

fn settle(config: &mut Config) {
    config.browser.settle(data_folder().as_deref());
    config.agents.settle(shared_folder().as_deref());
    config.mcp.settle(shared_folder().as_deref());
}

/// `.offhand` in the home folder, for what every offhand process of the
/// person must see alike. Not `data_folder`: a client that is a packaged
/// Windows app gives each program it starts a private copy of what that
/// writes under `%LOCALAPPDATA%` and `%APPDATA%`. Nor `$XDG_RUNTIME_DIR`:
/// MCP clients start a server with a few variables of their own, `HOME`
/// among them and that one not. None when the system names no home.
#[cfg(not(test))]
fn shared_folder() -> Option<PathBuf> {
    env::home_dir().map(|home| home.join(".offhand"))
}

/// The file of the services the person said yes to (see `run::first`). It
/// is in `shared_folder` whatever the command line and the config file say:
/// neither may name where a yes is read from. None when the system names
/// no home.
pub fn services() -> Option<PathBuf> {
    shared_folder().map(|folder| folder.join("services.jsonl"))
}

/// A unit test has no business in the person's own list.
#[cfg(test)]
use crate::agents_tests::shared_folder;

/// The file `load` reads: `explicit` when given, otherwise the file in the
/// OS config folder when there is one. None means the defaults.
pub fn used(explicit: Option<&Path>) -> Option<PathBuf> {
    match explicit {
        Some(path) => Some(path.to_path_buf()),
        None => default_path().filter(|path| path.exists()),
    }
}

/// `%APPDATA%\offhand\config.toml` on Windows, `~/Library/Application
/// Support/offhand/config.toml` on macOS, `$XDG_CONFIG_HOME/offhand/config.toml`
/// (or `~/.config/...`) elsewhere.
fn default_path() -> Option<PathBuf> {
    let folder = if cfg!(windows) {
        folder_in("APPDATA")
    } else if cfg!(target_os = "macos") {
        home().map(|home| home.join("Library").join("Application Support"))
    } else {
        folder_in("XDG_CONFIG_HOME").or_else(|| home().map(|home| home.join(".config")))
    };
    folder.map(|folder| folder.join("offhand").join("config.toml"))
}

/// The folder offhand keeps its own data in, which is not its settings:
/// `%LOCALAPPDATA%\offhand` on Windows, `~/Library/Application
/// Support/offhand` on macOS, `$XDG_DATA_HOME/offhand` (or
/// `~/.local/share/...`) elsewhere. None when the OS names no such place.
fn data_folder() -> Option<PathBuf> {
    let folder = if cfg!(windows) {
        folder_in("LOCALAPPDATA")
    } else if cfg!(target_os = "macos") {
        home().map(|home| home.join("Library").join("Application Support"))
    } else {
        folder_in("XDG_DATA_HOME").or_else(|| home().map(|home| home.join(".local").join("share")))
    };
    folder.map(|folder| folder.join("offhand"))
}

fn home() -> Option<PathBuf> {
    folder_in("HOME")
}

/// The folder `variable` names. An empty value or a relative path counts as
/// not set, as the XDG Base Directory specification has it: either would
/// lead into the folder offhand was started in, whose files may be anyone's.
fn folder_in(variable: &str) -> Option<PathBuf> {
    env::var_os(variable)
        .map(PathBuf::from)
        .filter(|folder| folder.is_absolute())
}
