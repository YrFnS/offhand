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
//!
//! One session has a folder at a time: it holds the folder's mark file open,
//! shared with nobody. So of two that ask at the same moment Windows gives
//! it to one, and it is free again when that session ends, however it ends.
//! Until the mark is there they take turns (see `Turn`). A session that
//! finds a folder held asks for the next one beside it (see `first_free`),
//! and all said above holds for each of them. The first is the one the
//! settings name, so it is an error when that one is not offhand's to use.
//!
//! Only the first is ever kept. Those beside it are spares: each is empty
//! when a session gets it and is emptied when that session ends, so no
//! session finds there what another left. The mark of a spare says that it
//! is one. A folder of such a name without that is somebody's, or the
//! profile another config file names: it is left as it is, and the next is
//! asked for. A session that is killed empties nothing, so the next one to
//! start a browser empties what it left (see `clear_spares`).
//!
//! The browser of a session that has ended may still be ending: 3 s was
//! usual, and with the computer at its limit it had files of its folder open
//! for 12 s and was listed for 25 s (Edge 159). A browser started on the
//! folder meanwhile gives up. So the next session takes the folder and waits
//! for those files, since what is kept there is wanted, and what is not is to
//! go: for `KEPT` or `EMPTIED`, and then it asks for the next folder.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::os::windows::fs::{FileExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::thread::{self, sleep};
use std::time::{Duration, Instant};

use offhand_core::config::{Browser, MARK, own_folder, profile_text};
use offhand_core::error::{Error, ErrorCode};
use offhand_core::text::printable;
use windows::Win32::Foundation::{HANDLE, WAIT_ABANDONED, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{CreateMutexW, ReleaseMutex, WaitForSingleObject};
use windows::core::{Owned, w};

use super::OwnDesktop;
use super::profile_files::{
    Listing, SHARING_VIOLATION, emptied, holds_nothing, listing, open_in, written,
};
use crate::own_open;

/// What the mark of a spare says. That of a folder the settings name is
/// empty (see the module's note).
const SPARE: &[u8] = b"spare";

/// How long a kept folder is given to let go of its files once its browser
/// was ended. One that is to be emptied is given less
/// (`profile_files::EMPTIED`): the sign-ins in this one are in no other.
const KEPT: Duration = Duration::from_secs(10);

/// How long a session waits for its `Turn`, which takes another some
/// milliseconds.
const TURN: Duration = Duration::from_secs(10);

/// The profile folder, while one session has it: the session holds its
/// mark file open, shared with nobody.
pub(crate) struct Profile {
    /// The folder by the path Windows has for it.
    pub(crate) folder: PathBuf,
    /// Whether what is in it stays when this is dropped.
    keep: bool,
    mark: File,
}

impl Profile {
    /// Takes the folder `settings` names, or the first spare that can be had
    /// when another session has that, or is `refused` when there is none
    /// (see the module's note). `ending` says whether a browser of any
    /// session is ending now.
    pub(crate) fn first_free(settings: &Browser, ending: impl Fn() -> bool) -> Result<Self, Error> {
        settings.folders_text()?;
        let most = settings.max_profiles;
        let mut last = String::new();
        for number in 1..=most {
            let folder = settings.folder(number);
            let taken = match number {
                1 => Self::take(&folder, settings.keep_profile),
                _ => Self::spare(&folder),
            };
            last = match taken {
                Ok(taken) if taken.keep && !taken.let_go(&ending) => {
                    let shown = printable(&folder.display().to_string());
                    format!("a program still has files open in the folder `{shown}`")
                }
                Err(not_had) if number > 1 || not_had.code == ErrorCode::Refused => not_had.message,
                answer => return answer,
            };
        }
        // Short, since `last` names a path and an error is cut at its end.
        let message = format!(
            "no profile folder is free, so nothing was started: offhand may have {most} \
             (browser.max_profiles). Wait until a session with a browser has ended, or ask the \
             person to raise that. The last one: {last}"
        );
        Err(Error::new(ErrorCode::Refused, message))
    }

    /// `first_free`, and then empties the spares that killed sessions left
    /// full, on a thread of its own: a full folder takes seconds. It may end
    /// with this process: the next session does what is left.
    pub(crate) fn for_session(
        settings: &Browser,
        ending: impl Fn() -> bool,
    ) -> Result<Self, Error> {
        let taken = Self::first_free(settings, ending)?;
        let settings = settings.clone();
        _ = thread::Builder::new().spawn(move || Self::clear_spares(&settings));
        Ok(taken)
    }

    /// Takes `folder`, the one the settings name, for this session, making
    /// it when it is not there, and empties it unless it is to be kept.
    /// `invalid_config` for a folder offhand may not use, `refused` for one
    /// another session has, or one a program still has files open in that
    /// are to be removed. A folder that was there is taken only when it
    /// holds offhand's mark.
    pub(crate) fn take(folder: &Path, keep: bool) -> Result<Self, Error> {
        let mut taken = Self::held(folder)?;
        let was_spare = taken.is_spare()?;
        if was_spare || !keep {
            taken.clear()?;
        }
        if was_spare {
            (taken.mark.set_len(0)).map_err(|error| failed("mark", folder, &error))?;
        }
        taken.keep = keep;
        Ok(taken)
    }

    /// Takes `folder`, one beside the folder the settings name, and empties
    /// it. As `take`, and `invalid_config` too for a link, and for a folder
    /// that holds something and has no mark of a spare.
    pub(crate) fn spare(folder: &Path) -> Result<Self, Error> {
        let not_a_spare = || {
            let shown = printable(&folder.display().to_string());
            let message = format!("the folder `{shown}` is not one offhand made for one session");
            Error::new(ErrorCode::InvalidConfig, message)
        };
        if folder.is_symlink() {
            return Err(not_a_spare());
        }
        let mut taken = Self::held(folder)?;
        if !taken.is_spare()? {
            let nothing = holds_nothing(&taken.folder);
            if !nothing.map_err(|error| failed("read", folder, &error))? {
                return Err(not_a_spare());
            }
            (taken.mark.seek_write(SPARE, 0)).map_err(|error| failed("mark", folder, &error))?;
        }
        taken.clear()?;
        taken.keep = false;
        Ok(taken)
    }

    /// Empties each spare that a session which was killed left full: every
    /// folder beside the first that has its name and a number, one past
    /// `browser.max_profiles` too, since that may have been lowered.
    pub(crate) fn clear_spares(settings: &Browser) {
        let first = &settings.profile;
        let (Some(beside), Some(name)) = (first.parent(), first.file_name()) else {
            return;
        };
        let begins = format!("{}-", name.to_string_lossy()).to_lowercase();
        for entry in fs::read_dir(beside).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().to_lowercase();
            let number = name.strip_prefix(&begins).map(str::parse::<u32>);
            let folder = entry.path();
            if matches!(number, Some(Ok(_))) && matches!(holds_nothing(&folder), Ok(false)) {
                drop(Self::spare(&folder));
            }
        }
    }

    /// What the caller is told when this is a spare in the place of the
    /// folder that `settings` keep: a page finds a stranger there, and no
    /// sign-in lasts. Nothing for the kept one, and where none is kept.
    pub(crate) fn stands_in(&self, settings: &Browser) -> Option<String> {
        (settings.keep_profile && !self.keep).then(|| {
            "this session's browser has an empty profile, signed in nowhere, since the kept one \
             is in use. What it stores is deleted when the session ends"
                .to_owned()
        })
    }

    /// Whether its mark says that it is a spare.
    fn is_spare(&self) -> Result<bool, Error> {
        let mut says = Vec::new();
        let read = (&self.mark).read_to_end(&mut says);
        read.map_err(|error| failed("read the mark of", &self.folder, &error))?;
        Ok(says == SPARE)
    }

    /// Removes all it holds but the mark, or is `refused`.
    fn clear(&self) -> Result<(), Error> {
        emptied(&self.folder).map_err(|error| {
            let shown = printable(&self.folder.display().to_string());
            let message = format!("the folder `{shown}` could not be emptied: {error}");
            Error::new(ErrorCode::Refused, message)
        })
    }

    /// `folder`, made when it is not there and with its mark held, and
    /// nothing in it changed.
    fn held(folder: &Path) -> Result<Self, Error> {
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
        let failed = |to: &str, error: &io::Error| failed(to, folder, error);
        let turn = Turn::wait();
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
        mark.read(true).write(true).create(true).truncate(false);
        mark.share_mode(0);
        let mark = mark.open(real.join(MARK)).map_err(|error| {
            if error.raw_os_error() != Some(SHARING_VIOLATION) {
                return failed("mark", &error);
            }
            let message =
                format!("another session of offhand has its browser on the folder `{shown}`");
            Error::new(ErrorCode::Refused, message)
        })?;
        drop(turn);
        Ok(Self {
            folder: real,
            keep: true,
            mark,
        })
    }

    /// Whether within `KEPT` no program has a file of the folder open. A
    /// browser that runs has one at the top (Chromium's `lockfile`), so the
    /// whole folder, which may hold many files, is looked through only while
    /// one is `ending`.
    fn let_go(&self, ending: impl Fn() -> bool) -> bool {
        let until = Instant::now() + KEPT;
        while open_in(&self.folder, ending()) {
            if Instant::now() >= until {
                return false;
            }
            sleep(Duration::from_millis(50));
        }
        true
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
        if !self.keep {
            _ = emptied(&self.folder);
        }
    }
}

fn failed(to: &str, folder: &Path, error: &io::Error) -> Error {
    let shown = printable(&folder.display().to_string());
    let message = format!(
        "Windows could not {to} the browser's profile folder `{shown}` (browser.profile): \
         {error}; nothing was started"
    );
    Error::new(ErrorCode::Io, message)
}

/// This thread's turn to look at a folder, make it and mark it, which one
/// session does at a time: a folder that another has made and not marked yet
/// would be taken for somebody else's.
struct Turn(Owned<HANDLE>);

impl Turn {
    /// None when it did not come within `TURN`, or Windows gives no such
    /// mutex. The look goes on without: the mark still lets one session have
    /// a folder, and the worst is that one just made, and not marked yet, is
    /// taken for somebody else's. A spare is then passed over, and the first
    /// folder is `invalid_config` for that one `open`.
    fn wait() -> Option<Self> {
        // SAFETY: the name is a literal that ends in a zero, no security
        // attributes are given, as the call allows, and the handle it gives
        // is closed once, by what holds it from here on.
        let turn = unsafe {
            let made = CreateMutexW(None, false, w!("Local\\offhand-profile-folder"));
            Owned::new(made.ok()?)
        };
        // SAFETY: the handle is the open one of the mutex.
        let came = unsafe { WaitForSingleObject(*turn, TURN.as_millis() as u32) };
        // Abandoned: the thread whose turn it was has ended in it.
        (came == WAIT_OBJECT_0 || came == WAIT_ABANDONED).then_some(Self(turn))
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        // SAFETY: the handle is open, and this thread has the mutex: `wait`
        // gave it, and a raw handle keeps a `Turn` on its thread.
        _ = unsafe { ReleaseMutex(*self.0) };
    }
}

/// The path Windows has for `folder`, which is there: every link followed,
/// every part as the disk spells it, and written plainly.
pub(super) fn real(folder: &Path) -> io::Result<PathBuf> {
    let found = fs::canonicalize(folder)?;
    let text = (found.to_str()).ok_or_else(|| io::Error::other("its path is not text"))?;
    let plain = match text.strip_prefix(r"\\?\UNC\") {
        Some(share) => format!(r"\\{share}"),
        None => text.strip_prefix(r"\\?\").unwrap_or(text).to_owned(),
    };
    Ok(PathBuf::from(plain))
}

impl OwnDesktop {
    /// The profile folder this desktop's browser runs on, taken for the one
    /// at `program` at the first call and held until the desktop is dropped.
    pub(super) fn profile(&self, settings: &Browser, program: &str) -> Result<&Profile, Error> {
        if let Some(taken) = self.profile.get() {
            return Ok(taken);
        }
        let ending = || own_open::ending(program).unwrap_or(false);
        let taken = Profile::for_session(settings, ending)?;
        self.notes.borrow_mut().extend(taken.stands_in(settings));
        Ok(self.profile.get_or_init(|| taken))
    }
}
