//! Finds and reads the config file.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use offhand_core::config::Config;
use offhand_core::error::{Error, ErrorCode};

/// Loads `explicit` when given. Otherwise loads the file in the OS config
/// folder, or the defaults when that file does not exist. Either way the
/// folder of the browser's profile is made whole from offhand's own data
/// folder, and refused when it is not one offhand may use (see
/// `Browser::settle`).
pub fn load(explicit: Option<&Path>) -> Result<Config, Error> {
    let Some(path) = used(explicit) else {
        let mut config = Config::default();
        config.browser.settle(data_folder().as_deref())?;
        return Ok(config);
    };
    let text = fs::read_to_string(&path).map_err(|error| {
        Error::new(
            ErrorCode::InvalidConfig,
            format!("{}: {error}", path.display()),
        )
    })?;
    let mut config = Config::from_toml(&text).map_err(|error| error.context(path.display()))?;
    let settled = config.browser.settle(data_folder().as_deref());
    settled.map_err(|error| error.context(path.display()))?;
    Ok(config)
}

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
        env::var_os("APPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        home().map(|home| home.join("Library").join("Application Support"))
    } else {
        env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| home().map(|home| home.join(".config")))
    };
    folder.map(|folder| folder.join("offhand").join("config.toml"))
}

/// The folder offhand keeps its own data in, which is not its settings:
/// `%LOCALAPPDATA%\offhand` on Windows, `~/Library/Application
/// Support/offhand` on macOS, `$XDG_DATA_HOME/offhand` (or
/// `~/.local/share/...`) elsewhere. None when the OS names no such place.
fn data_folder() -> Option<PathBuf> {
    let folder = if cfg!(windows) {
        env::var_os("LOCALAPPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        home().map(|home| home.join("Library").join("Application Support"))
    } else {
        env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| home().map(|home| home.join(".local").join("share")))
    };
    folder.map(|folder| folder.join("offhand"))
}

fn home() -> Option<PathBuf> {
    env::var_os("HOME").map(PathBuf::from)
}
