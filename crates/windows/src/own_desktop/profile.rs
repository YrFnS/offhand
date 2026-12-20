//! The profile folder of the browser on the agent's own desktop: which
//! folder is taken, how one session holds it, and what shows that the
//! browser runs on it.
//!
//! The browser is told the folder as text and reads that text itself, so
//! the folder is judged three times: as it is spelled (see
//! `offhand_core::config::profile_text`), as it is on disk before anything
//! is made, and by the path Windows has for it once it is there, which is
//! the path the browser is given. A spelling that Windows reads as another
//! folder, a link and a folder of another case all end at that one path.
//!
//! A browser that cannot make or see the folder it was told falls back to
//! its own default profile, which is the person's. So a start is held to
//! what it leaves in the folder (see `used`).

use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io;
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime};

use offhand_core::config::{Browser, MARK, own_folder, profile_text};
use offhand_core::error::{Error, ErrorCode};
use offhand_core::text::printable;

use super::OwnDesktop;

/// The code Windows gives for a file another process holds open unshared.
const SHARING_VIOLATION: i32 = 32;

/// How long an emptied profile folder is given to let go of its files once
/// the browser was ended: its processes end a moment after their job does.
const EMPTIED: Duration = Duration::from_secs(5);

/// The profile folder, while one session has it: the session holds its
/// mark file open, shared with nobody.
pub(crate) struct Profile {
    /// The folder by the path Windows has for it.
    pub(crate) folder: PathBuf,
    keep: bool,
    _mark: File,
}

/// What the top of a profile folder holds beside the mark: each name, and
/// when it was last written.
pub(crate) type Listing = Vec<(OsString, Option<SystemTime>)>;

impl Profile {
    /// Takes `folder` for this session, making it when it is not there,
    /// and empties it unless it is to be kept. `invalid_config` for a
    /// folder offhand may not use, `refused` for one another session has.
    /// A folder that was there is taken only when it holds offhand's mark.
    pub(crate) fn take(folder: &Path, keep: bool) -> Result<Self, Error> {
        let shown = printable(&folder.display().to_string());
        if !folder.is_absolute() {
            return Err(Error::new(
                ErrorCode::Unsupported,
                format!(
                    "the browser's profile folder `{shown}` (browser.profile) is no whole path, \
                     and offhand found no data folder of its own to take it from; nothing was \
                     started"
                ),
            ));
        }
        let failed = |to: &str, error: &io::Error| {
            let message = format!(
                "Windows could not {to} the browser's profile folder `{shown}` \
                 (browser.profile): {error}; nothing was started"
            );
            Error::new(ErrorCode::Io, message)
        };
        // As it is named, before anything is made.
        profile_text(folder)?;
        own_folder(folder, false)?;
        let made = !(folder.try_exists()).map_err(|error| failed("look for", &error))?;
        if made {
            fs::create_dir_all(folder).map_err(|error| failed("make", &error))?;
        }
        // And as Windows has it, now that it is there.
        let real = real(folder).map_err(|error| failed("find", &error))?;
        if let Err(not_own) = profile_text(&real).and_then(|()| own_folder(&real, made)) {
            if made {
                _ = fs::remove_dir(&real);
            }
            return Err(not_own);
        }
        let mut mark = OpenOptions::new();
        mark.write(true).create(true).truncate(false).share_mode(0);
        let mark = mark.open(real.join(MARK)).map_err(|error| {
            if error.raw_os_error() != Some(SHARING_VIOLATION) {
                return failed("mark", &error);
            }
            let message = format!(
                "another session of offhand has its browser on the profile folder `{shown}` \
                 (browser.profile), and one browser runs on a profile at a time. End that \
                 session, or give this one another folder; nothing was started"
            );
            Error::new(ErrorCode::Refused, message)
        })?;
        if !keep {
            empty(&real).map_err(|error| failed("empty", &error))?;
        }
        Ok(Self {
            folder: real,
            keep,
            _mark: mark,
        })
    }

    /// What the top of the folder holds now.
    pub(crate) fn listing(&self) -> Listing {
        listing(&self.folder)
    }

    /// Whether a browser that was started after `before` was read uses
    /// this folder: within `wait`, something at its top is new or was
    /// written since. A browser writes its own files there as it starts.
    pub(crate) fn used(&self, before: &Listing, wait: Duration) -> bool {
        let until = Instant::now() + wait;
        loop {
            if written(before, &self.folder) {
                return true;
            }
            if Instant::now() >= until {
                return false;
            }
            sleep(Duration::from_millis(50));
        }
    }
}

impl Drop for Profile {
    fn drop(&mut self) {
        let until = Instant::now() + EMPTIED;
        while !self.keep && empty(&self.folder).is_err() && Instant::now() < until {
            sleep(Duration::from_millis(50));
        }
    }
}

/// The path Windows has for `folder`, which is there: every link followed,
/// every part as the disk spells it, and written plainly.
fn real(folder: &Path) -> io::Result<PathBuf> {
    let found = fs::canonicalize(folder)?;
    let text = (found.to_str()).ok_or_else(|| io::Error::other("its path is not text"))?;
    let plain = match text.strip_prefix(r"\\?\UNC\") {
        Some(share) => format!(r"\\{share}"),
        None => text.strip_prefix(r"\\?\").unwrap_or(text).to_owned(),
    };
    Ok(PathBuf::from(plain))
}

/// What the top of `folder` holds beside the mark. A folder that cannot
/// be read holds nothing.
pub(crate) fn listing(folder: &Path) -> Listing {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let entries = entries.flatten().filter(|entry| entry.file_name() != MARK);
    entries
        .map(|entry| {
            let written = entry.metadata().and_then(|about| about.modified()).ok();
            (entry.file_name(), written)
        })
        .collect()
}

/// Whether something at the top of `folder` is new or was written since
/// `before` was read.
pub(crate) fn written(before: &Listing, folder: &Path) -> bool {
    (listing(folder).iter()).any(|entry| !before.contains(entry))
}

/// Removes all that `folder` holds but its mark file. A link in it is
/// removed and not followed. What cannot be removed stops nothing else
/// from being: the first such error is given once the rest is gone.
fn empty(folder: &Path) -> io::Result<()> {
    let mut kept = Ok(());
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let path = entry.path();
        if entry.file_name() == MARK {
            continue;
        }
        let removed = if entry.file_type()?.is_dir() {
            fs::remove_dir_all(&path)
        } else {
            fs::remove_file(&path).or_else(|_| fs::remove_dir(&path))
        };
        kept = kept.and(removed);
    }
    kept
}

impl OwnDesktop {
    /// The profile folder this desktop's browser runs on, taken at the
    /// first call and held until the desktop is dropped.
    pub(super) fn profile(&self, settings: &Browser) -> Result<&Profile, Error> {
        if let Some(taken) = self.profile.get() {
            return Ok(taken);
        }
        let taken = Profile::take(&settings.profile, settings.keep_profile)?;
        Ok(self.profile.get_or_init(|| taken))
    }
}
