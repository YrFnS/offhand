//! The `[browser]` settings: the browser that shows an address a session
//! on the agent's own desktop opens.
//!
//! That browser runs on a profile folder of offhand's own and never on the
//! person's: it is started with the folder named on its command line, and
//! with `SIGNED_OUT`, which keeps it from signing that profile in to the
//! person's account. Neither is a setting. A file can say which browser,
//! where the folder is, whether it is kept, and how the window is shown.
//!
//! The agent can write the config file, so no value of it may turn a
//! safety rule off. The flags a file may add are the few of `SHOWN`, and
//! any other is refused: a flag can open the browser to another program,
//! load code into it, or move it to another profile. The folder is held to
//! one spelling, since the browser reads the text itself and Windows reads
//! some spellings as another folder than the text says.

use std::fs;
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};

use serde::Deserialize;

use crate::error::{Error, ErrorCode};
use crate::text::printable;

/// What the browser is always started with, after its profile folder: the
/// flags that keep a new profile without an account. Without the three
/// after the first, Edge signs a new profile in to the Microsoft account of the
/// person logged on to Windows and syncs their extensions into it; the
/// canary test of the Windows platform judges them on every newer Edge. A
/// browser that knows none of them ignores them.
///
/// `msEdgeOnRampImport` is off because with it on the first start of a new
/// profile copies the person's Internet Explorer history into it: Edge 159
/// put 25 addresses there in every run, and none with it off. The ignored
/// test `tests/own_new_profile.rs` judges it.
///
/// `CalculateNativeWinOcclusion` is off as well, in the one
/// `--disable-features` a browser reads (it takes the last of two). With
/// it on, a Chromium browser takes its window to be covered while the
/// person's display is off, and its window then lists no page at all:
/// Edge 159 on the agent's own desktop listed 50 lines and no document
/// with the display off, and the page's 503 with the feature off.
///
/// `msEdgeTranslate` and the last flag keep two bubbles of Edge away that
/// came in front of every page. One offers to translate it, a second or so
/// after it is there. The other offers to restore the pages of a browser
/// that did not close, which a session's never does: it is ended with all
/// else on its desktop.
pub const SIGNED_OUT: [&str; 5] = [
    "--no-first-run",
    "--disable-features=msImplicitSignin,msEdgeOnRampImport,CalculateNativeWinOcclusion,msEdgeTranslate",
    "--disable-sync",
    "--disable-extensions",
    "--hide-crash-restore-bubble",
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

/// The flags a file may add, each `--name` or `--name=value`. Each only
/// changes how the browser's window is shown: its colours, its scale, its
/// language, its place and its size. Each name is one the installed Edge
/// 159 holds. Not a setting: see the module's note.
pub const SHOWN: [&str; 6] = [
    "--force-dark-mode",
    "--force-device-scale-factor",
    "--lang",
    "--start-maximized",
    "--window-position",
    "--window-size",
];

/// The longest whole path of a profile folder, in UTF-16 units. A browser
/// is a program without long-path support: it sees no path past 260, and
/// one that cannot make or see the folder it was told falls back to its
/// own default profile, the person's. This leaves it room below the folder.
pub const PROFILE_CHARS: usize = 200;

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
    /// Windows. Spelled as `profile_text` asks, and at a start never a
    /// folder that was there without offhand's mark, or one inside a
    /// browser's own profile folder (see `own_folder`).
    /// One session's browser runs on it at a time: the first to start one,
    /// until that session ends. Any other meanwhile gets a spare, the first
    /// folder beside it that is free: `browser-2`, `browser-3` and so on
    /// (see `folder`).
    pub profile: PathBuf,
    /// How many such folders there may be, `profile` with them, and so how
    /// many sessions can have a browser at the same time. One more is
    /// refused its browser.
    pub max_profiles: u32,
    /// Whether what the browser stored in `profile` stays between two
    /// sessions: the agent's own sign-ins, cookies and history. False
    /// empties the folder before a session's browser starts and after it
    /// ends. A spare is always emptied so, whatever this says: a session
    /// that gets one is signed in nowhere, and a sign-in it makes is gone
    /// when it ends. A session that is killed empties nothing: what it
    /// stored stays until the next session starts a browser.
    pub keep_profile: bool,
    /// Flags the browser is started with beside offhand's own: those of
    /// `SHOWN` and no other, each `--name` or `--name=value` with a value
    /// of letters, digits, `,`, `.`, `-` and `_`.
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
            max_profiles: 8,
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
        self.folders_text()?;
        self.flags.iter().try_for_each(|flag| check_flag(flag))
    }

    /// Profile folder number `number`, from 1: `profile`, and then the one
    /// beside it whose name ends in `-2`, `-3` and so on.
    pub fn folder(&self, number: u32) -> PathBuf {
        match self.profile.file_name() {
            Some(name) if number > 1 => {
                let mut name = name.to_owned();
                name.push(format!("-{number}"));
                self.profile.with_file_name(name)
            }
            Some(_) | None => self.profile.clone(),
        }
    }

    /// Fails when `profile_text` does for `profile`, or for the last of the
    /// folders beside it, which has the longest name: so a path with no room
    /// for the number fails for the first session, not for a later one.
    pub fn folders_text(&self) -> Result<(), Error> {
        profile_text(&self.profile)?;
        profile_text(&self.folder(self.max_profiles))
            .map_err(|error| error.context("the last folder that browser.max_profiles allows"))
    }

    /// Makes a relative `profile` whole, from `data`, offhand's own data
    /// folder. With no data folder a relative path stays as it is, and a
    /// platform that is handed it has no folder to use. It reads nothing
    /// on the machine: what the folder holds is judged when a browser is
    /// about to start (see `own_folder`), so a folder that cannot be read
    /// fails that start and no other command.
    pub fn settle(&mut self, data: Option<&Path>) {
        if let (true, Some(data)) = (self.profile.is_relative(), data) {
            self.profile = data.join(&self.profile);
        }
    }

    /// What follows the profile folder on the browser's command line:
    /// `SIGNED_OUT`, then the file's own flags.
    pub fn flags(&self) -> impl Iterator<Item = &str> {
        let own = self.flags.iter().map(String::as_str);
        SIGNED_OUT.into_iter().chain(own)
    }
}

/// Fails for a flag whose name is not one of `SHOWN`, or whose value holds
/// more than letters, digits, `,`, `.`, `-` and `_`: nothing that could
/// end or split the command line it is written into.
fn check_flag(flag: &str) -> Result<(), Error> {
    let (name, value) = flag.split_once('=').unwrap_or((flag, ""));
    let in_value = |c: char| c.is_ascii_alphanumeric() || matches!(c, ',' | '.' | '-' | '_');
    if SHOWN.contains(&name) && value.chars().all(in_value) {
        return Ok(());
    }
    Err(invalid(format!(
        "browser.flags holds `{}`, and the only flags a file may add are those that change how \
         the browser's window is shown: {}, each alone or with `=` and a value of letters, \
         digits, `,`, `.`, `-` and `_`. Any other flag could open the browser to another \
         program or move it to another profile, so none is passed",
        printable(flag),
        SHOWN.join(", ")
    )))
}

/// Fails when `profile` is not spelled as a profile folder must be. It
/// reads nothing on the machine. The browser is given the text and reads
/// it itself, so a spelling Windows takes for another folder than the text
/// says is refused: a path that starts `\\?\` or `\\.\`, and a part that
/// ends in a space or a dot, which Windows drops. So is a path longer than
/// `PROFILE_CHARS`.
pub fn profile_text(profile: &Path) -> Result<(), Error> {
    let parts = || profile.components();
    if parts().next().is_none() || parts().any(|part| part == Component::ParentDir) {
        return Err(invalid(
            "browser.profile must name a folder, with no `..` in its path".to_owned(),
        ));
    }
    let text = profile.to_string_lossy().replace('/', "\\");
    let refused = |why: &str| {
        let shown = printable(&profile.display().to_string());
        invalid(format!("browser.profile is `{shown}`, {why}"))
    };
    if text.starts_with(r"\\?\") || text.starts_with(r"\\.\") {
        return Err(refused(
            "and a path that starts `\\\\?\\` or `\\\\.\\` is read by Windows as written and by a \
             browser otherwise. Write the plain path",
        ));
    }
    if text.split('\\').any(|part| part.ends_with([' ', '.'])) {
        return Err(refused(
            "and a part of it ends in a space or a dot, which Windows drops: the folder that \
             is used would be another than the one named. Write each part without them",
        ));
    }
    if text.encode_utf16().count() > PROFILE_CHARS {
        return Err(refused(&format!(
            "which is longer than {PROFILE_CHARS} characters: a browser sees no path past 260 \
             and needs room below its folder. Name a shorter one"
        )));
    }
    Ok(())
}

/// Fails when `folder`, a whole path, is not one offhand may keep a
/// browser's profile in. It reads the folder and those above it, and
/// changes nothing. `made` says that the caller made the folder just now.
/// Two folders are refused:
/// - one that was there before and does not hold `MARK`, even an empty
///   one: offhand did not make it. A browser's own profile folder is such
///   a folder, and so is any folder of a person's, which
///   `keep_profile = false` would empty of what they put there later. One
///   the caller made must hold nothing but `MARK`.
/// - one inside a browser's profile folder: a folder above it holds the
///   file a browser keeps at the top of its own, or `MARK`. Offhand empties
///   some of the folders it marked, with all that is inside.
///
/// A platform asks this of the folder's real path before it starts a
/// browser. Nothing asks it when the config is loaded.
pub fn own_folder(folder: &Path, made: bool) -> Result<(), Error> {
    let shown = printable(&folder.display().to_string());
    let refused = |why: &str| {
        invalid(format!(
            "browser.profile is `{shown}`, {why}. Name a folder that is not there yet"
        ))
    };
    match fs::read_dir(folder) {
        Ok(entries) => {
            let names: Vec<_> = entries.flatten().map(|entry| entry.file_name()).collect();
            let marked = names.iter().any(|name| name == MARK);
            if !marked && !(made && names.is_empty()) {
                return Err(refused(
                    "which holds no mark of offhand's: offhand did not make it, and it may be \
                     a browser's own profile folder or a folder of the person's",
                ));
            }
        }
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => return Err(refused(&format!("which cannot be read ({error})"))),
    }
    let above = folder.ancestors().skip(1);
    if above
        .into_iter()
        .any(|above| above.join(BROWSER_DATA).is_file() || above.join(MARK).is_file())
    {
        return Err(refused("which is inside a browser's own profile folder"));
    }
    Ok(())
}
