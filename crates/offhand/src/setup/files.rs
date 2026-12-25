//! The settings files of the harnesses on this computer: where they are, what
//! each would get, and the write.

use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, ErrorKind, Write as _};
use std::path::{Path, PathBuf};
use std::process;

use serde_json::Value;

use super::change::{self, Change};
use crate::mcp::print_config::{HARNESSES, Harness, NAME, Own};

/// One harness that is on this computer.
pub struct Found {
    pub harness: &'static Harness,
    pub file: PathBuf,
    /// The text of the file. None when there is no file yet.
    pub before: Option<String>,
    /// What connecting it would change. The error says why offhand leaves the
    /// file alone.
    pub change: Result<Change, String>,
}

/// The harnesses whose settings are on this computer, each with the change
/// that has it start `exe` with `args`. `variable` reads the environment.
pub fn find(
    home: Option<&Path>,
    variable: &dyn Fn(&str) -> Option<OsString>,
    exe: &str,
    args: &[String],
) -> Vec<Found> {
    let here = |harness: &'static Harness| {
        let file = place(&harness.own, home, variable)?;
        let folder = file.parent()?;
        // A folder of its own says that the harness is here, where it has no
        // file yet. The home folder says nothing.
        if !file.is_file() && (Some(folder) == home || !folder.is_dir()) {
            return None;
        }
        Some(looked_at(harness, file, &(harness.entry)(exe, args)))
    };
    HARNESSES.iter().filter_map(here).collect()
}

fn place(
    own: &Own,
    home: Option<&Path>,
    variable: &dyn Fn(&str) -> Option<OsString>,
) -> Option<PathBuf> {
    let named = own.variable.and_then(variable);
    let folder = named
        .filter(|folder| !folder.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            let home = home?;
            Some(match own.folder {
                "" => home.to_owned(),
                folder => home.join(folder),
            })
        })?;
    // Its name may have a folder in it, so each part is joined by itself, for
    // Windows.
    Some(folder.join(own.file.split('/').collect::<PathBuf>()))
}

/// `whole` is the file as `mcp --print-config` prints it: the entry alone.
fn looked_at(harness: &'static Harness, file: PathBuf, whole: &str) -> Found {
    let (before, change) = match fs::read_to_string(&file) {
        Ok(before) => {
            let change = change(harness, &before, whole);
            (Some(before), change)
        }
        Err(error) if error.kind() == ErrorKind::NotFound => {
            let text = format!("{whole}\n");
            (None, Ok(Change::Add { at: 0, text }))
        }
        Err(error) => (None, Err(format!("it cannot be read: {error}"))),
    };
    Found {
        harness,
        file,
        before,
        change,
    }
}

fn change(harness: &Harness, before: &str, whole: &str) -> Result<Change, String> {
    let Some(within) = harness.within else {
        return change::toml(before, "mcp_servers", NAME, whole);
    };
    let entry: Value = serde_json::from_str(whole).map_err(|error| error.to_string())?;
    let entry = within.iter().fold(&entry, |object, name| &object[*name]);
    change::json(before, within, NAME, &entry[NAME])
}

impl Found {
    /// Whether the harness starts offhand already.
    pub fn is_connected(&self) -> bool {
        self.change == Ok(Change::Has)
    }

    /// Makes the change, if the file is still what it was when the person was
    /// shown the change. The file is replaced whole, so that the harness never
    /// reads half of one.
    pub fn add(&self) -> io::Result<()> {
        let change = self.change.clone().map_err(io::Error::other)?;
        let now = match fs::read_to_string(&self.file) {
            Ok(now) => Some(now),
            Err(error) if error.kind() == ErrorKind::NotFound => None,
            Err(error) => return Err(error),
        };
        if now != self.before {
            return Err(io::Error::other(
                "the file changed while you were asked; run `offhand setup` again",
            ));
        }
        let after = change.made(self.before.as_deref().unwrap_or_default());
        if self.before.is_none() {
            return File::create_new(&self.file)?.write_all(after.as_bytes());
        }
        // The file a link leads to is replaced, and the link stays.
        let file = fs::canonicalize(&self.file)?;
        let mut new = file.clone().into_os_string();
        new.push(format!(".offhand-{}", process::id()));
        let new = PathBuf::from(new);
        let written = replace(&file, &new, &after);
        if written.is_err() {
            _ = fs::remove_file(&new);
        }
        written
    }
}

/// Writes `text` to `new`, as private as `file` is, and puts it in the place
/// of `file`.
fn replace(file: &Path, new: &Path, text: &str) -> io::Result<()> {
    let mut made = File::create_new(new)?;
    // Before the text, which may hold a key of the person's.
    made.set_permissions(fs::metadata(file)?.permissions())?;
    made.write_all(text.as_bytes())?;
    made.sync_all()?;
    drop(made);
    fs::rename(new, file)
}
