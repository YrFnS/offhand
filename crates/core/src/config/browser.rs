//! The `[browser]` settings: the browser that shows an address a session
//! on the agent's own desktop opens.
//!
//! That browser runs on a profile folder of offhand's own and never on the
//! person's: it is started with the folder named on its command line, and
//! with `SIGNED_OUT`, which keeps it from signing that profile in to the
//! person's account. Neither is a setting. A file can say which browser,
//! where the folder is, whether it is kept, and add flags of its own.
//!
//! A flag reaches the browser as it is written. A file that names a flag
//! names what the browser does with it, as a file that names an app in
//! `apps` names what is started: both are the person's to write.

use std::fs;
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};

use serde::Deserialize;

use crate::error::{Error, ErrorCode};
use crate::text::printable;

/// What the browser is always started with, after its profile folder: the
/// flags that keep a new profile without an account. Without the last
/// three, Edge signs a new profile in to the Microsoft account of the
/// person logged on to Windows and syncs their extensions into it; the
/// canary test of the Windows platform judges them on every newer Edge. A
/// browser that knows none of them ignores them.
pub const SIGNED_OUT: [&str; 4] = [
    "--no-first-run",
    "--disable-features=msImplicitSignin",
    "--disable-sync",
    "--disable-extensions",
];

/// The flag that names the profile folder, which offhand writes itself.
pub const PROFILE_FLAG: &str = "--user-data-dir";

/// The file offhand puts in a profile folder it made, and holds open while
/// a session's browser runs on it. A folder that holds anything and not
/// this file is not offhand's, and is neither used nor emptied.
pub const MARK: &str = "offhand-profile";

/// The file a Chromium-family browser keeps at the top of its profile
/// folder: a folder that holds it is a browser's.
const BROWSER_DATA: &str = "Local State";

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Browser {
    /// The browsers to show an address in, each by its whole name in the
    /// Start menu, as `open` takes an app's name: the first that is
    /// installed is used. Each must be a Chromium-family browser, one that
    /// keeps all it stores in the folder `--user-data-dir` names. None
    /// turns `open` of an address off on the agent's own desktop.
    pub apps: Vec<String>,
    /// The folder the browser keeps its profile in. A relative path is
    /// taken from offhand's own data folder: `%LOCALAPPDATA%\offhand` on
    /// Windows. Not empty, with no `..` in it, and never a folder that
    /// holds files offhand did not put there or one inside a browser's own
    /// profile folder.
    pub profile: PathBuf,
    /// Whether what the browser stored in `profile` stays between two
    /// sessions: the agent's own sign-ins, cookies and history. False
    /// empties the folder before a session's browser starts and after it
    /// ends.
    pub keep_profile: bool,
    /// Flags the browser is started with beside offhand's own. Each is
    /// `--name` or `--name=value`, the name in lower-case letters, digits
    /// and `-`, with no space and no quote in it, and names no flag offhand
    /// passes itself.
    pub flags: Vec<String>,
}

impl Default for Browser {
    fn default() -> Self {
        Self {
            // Each read from a Start menu of Windows 11; Edge ships with it.
            apps: ["Microsoft Edge", "Google Chrome", "Brave"]
                .map(str::to_owned)
                .to_vec(),
            profile: PathBuf::from("browser"),
            // Kept: a profile made anew for every session meets every site
            // as a stranger, with its consent questions and its sign-in,
            // and starts slower. What stays is what the agent itself did.
            keep_profile: true,
            flags: Vec::new(),
        }
    }
}

fn invalid(message: String) -> Error {
    Error::new(ErrorCode::InvalidConfig, message)
}

impl Browser {
    /// Fails when a value is not in the shape its setting asks for. It
    /// reads nothing on the machine. An error names the setting.
    pub(super) fn check(&self) -> Result<(), Error> {
        if self.apps.iter().any(|app| app.trim().is_empty()) {
            return Err(invalid(
                "browser.apps holds a name that is empty".to_owned(),
            ));
        }
        let parts = || self.profile.components();
        if parts().next().is_none() || parts().any(|part| part == Component::ParentDir) {
            return Err(invalid(
                "browser.profile must name a folder, with no `..` in its path".to_owned(),
            ));
        }
        self.flags.iter().try_for_each(|flag| check_flag(flag))
    }

    /// Makes a relative `profile` whole, from `data`, offhand's own data
    /// folder, and then fails when that folder is not one offhand may use
    /// (see `own_folder`). With no data folder a relative path stays as it
    /// is, and a platform that is handed it has no folder to use.
    pub fn settle(&mut self, data: Option<&Path>) -> Result<(), Error> {
        if let (true, Some(data)) = (self.profile.is_relative(), data) {
            self.profile = data.join(&self.profile);
        }
        if self.profile.is_absolute() {
            own_folder(&self.profile)?;
        }
        Ok(())
    }

    /// What follows the profile folder on the browser's command line:
    /// `SIGNED_OUT`, then the file's own flags.
    pub fn flags(&self) -> impl Iterator<Item = &str> {
        let own = self.flags.iter().map(String::as_str);
        SIGNED_OUT.into_iter().chain(own)
    }
}

/// Fails for a flag that is not `--name` or `--name=value`, that could end
/// or split the command line it is written into, or that names a flag
/// offhand passes itself: a second `--user-data-dir` would put the browser
/// on another profile, the person's own among them.
fn check_flag(flag: &str) -> Result<(), Error> {
    let shown = printable(flag);
    let name_of = |flag: &'static str| flag.split_once('=').map_or(flag, |(name, _)| name);
    let name = flag.split_once('=').map_or(flag, |(name, _)| name);
    let letters = name.strip_prefix("--").unwrap_or_default();
    let in_name = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
    let plain = |c: char| !(c.is_whitespace() || c.is_control() || c == '"');
    if letters.is_empty() || !letters.chars().all(in_name) || !flag.chars().all(plain) {
        return Err(invalid(format!(
            "browser.flags holds `{shown}`, which is not a flag: write `--name` or \
             `--name=value`, the name in lower-case letters, digits and `-`, with no space and \
             no quote"
        )));
    }
    if name == PROFILE_FLAG || SIGNED_OUT.iter().any(|passed| name_of(passed) == name) {
        return Err(invalid(format!(
            "browser.flags holds `{shown}`, and offhand passes `{name}` itself: the profile \
             folder is browser.profile, and the flags that keep the profile signed out are not \
             a setting"
        )));
    }
    Ok(())
}

/// Fails when `folder`, a whole path, is not one offhand may keep a
/// browser's profile in. It reads the folder and those above it, and
/// changes nothing. Two folders are refused:
/// - one that holds something and not `MARK`: offhand did not make it. A
///   browser's own profile folder is such a folder, and so is any folder a
///   person keeps files in, which `keep_profile = false` would empty.
/// - one inside a browser's profile folder: a folder above it holds the
///   file a browser keeps at the top of its own.
///
/// A folder that is not there yet, an empty one and one that holds `MARK`
/// pass the first. A platform asks this again before it starts a browser.
pub fn own_folder(folder: &Path) -> Result<(), Error> {
    let shown = printable(&folder.display().to_string());
    let refused = |why: &str| {
        invalid(format!(
            "browser.profile is `{shown}`, {why}. Name a folder that is empty or not there yet"
        ))
    };
    match fs::read_dir(folder) {
        Ok(entries) => {
            let names: Vec<_> = entries.flatten().map(|entry| entry.file_name()).collect();
            if !names.is_empty() && !names.iter().any(|name| name == MARK) {
                return Err(refused(
                    "which holds files offhand did not put there, as a browser's own profile \
                     folder does",
                ));
            }
        }
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => return Err(refused(&format!("which cannot be read ({error})"))),
    }
    let above = folder.ancestors().skip(1);
    if above
        .into_iter()
        .any(|above| above.join(BROWSER_DATA).is_file())
    {
        return Err(refused("which is inside a browser's own profile folder"));
    }
    Ok(())
}
