//! `open` on the agent's own desktop: one app, by its name, started there.
//!
//! The app is the one the desktop lists, found as on the person's
//! (`open::resolve`), and its program is started with the variables that
//! put it on this desktop. It is refused where the program runs already
//! outside it: an app that allows one copy of itself could hand the start to
//! that copy, whose window comes to the front on the person's desktop. The
//! desktop of another agent is outside too, but for that no window of the
//! person's is taken, so a copy there does not count.
//!
//! Known limits.
//! - Only the program is compared, and what it was started as. A script
//!   that runs an app under a name that is neither is not told.
//! - A program that the person starts between the look and the start is not
//!   seen. One that ends at once with no window is told as that.

use std::fs;
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, Instant};

use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::{OpenTarget, Started};
use offhand_core::text::printable;

use super::marked;
use crate::open::{self, Launch};
use crate::platform::LinuxPlatform;
use crate::window_list;

/// How long an app that was started is watched for ending with no window.
/// One that hands over to its running copy does so within it. It is watched
/// no longer once a window has come.
const HANDS_OVER: Duration = Duration::from_millis(1000);
const LOOK: Duration = Duration::from_millis(50);
/// How many of the words a process was started with are compared: a script
/// is run as its interpreter, an option at times, and its own path.
const WORDS: usize = 3;

/// Whether the process that runs `file` and was started with `words` runs
/// the program at `program`: one that is no path of an app's own (its
/// interpreter's, `env`'s) is told by the words.
pub(crate) fn runs(program: &Path, file: Option<&Path>, words: &[u8]) -> bool {
    let real = |path: &Path| fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    let program = real(program);
    if file.is_some_and(|file| file == program) {
        return true;
    }
    let words = words.split(|byte| *byte == 0).take(WORDS);
    let mut paths = words
        .filter(|word| word.starts_with(b"/"))
        .filter_map(|word| str::from_utf8(word).ok());
    paths.any(|word| real(Path::new(word)) == program)
}

/// Whether a program at `launch` runs outside every desktop of offhand's own.
fn runs_elsewhere(launch: &Launch) -> bool {
    marked::processes().into_iter().any(|process| {
        let folder = PathBuf::from(format!("/proc/{process}"));
        let environ = marked::environ(process);
        // Empty for a process of another user, which takes no start of ours.
        !environ.is_empty() && !marked::of_any(&environ) && {
            let file = fs::read_link(folder.join("exe")).ok();
            let words = fs::read(folder.join("cmdline")).unwrap_or_default();
            // An interpreter runs many programs, which its words tell apart.
            let same = runs(&launch.program, file.as_deref(), &words);
            let has = |word: &&String| {
                let mut words = words.split(|byte| *byte == 0);
                words.any(|has| has == word.as_bytes())
            };
            let paths = launch.args.iter().filter(|word| word.starts_with('/'));
            same && paths.into_iter().all(|word| has(&word))
        }
    })
}

impl LinuxPlatform {
    /// What `Platform::open` does on the agent's own desktop.
    pub(crate) fn open_own(&mut self, target: &OpenTarget, names: usize) -> Result<(), Error> {
        let OpenTarget::App(name) = target else {
            return Err(Error::new(
                ErrorCode::Unsupported,
                "on the agent's own desktop on Linux `open` starts an app by its name so far, and \
                 shows no address and no folder; nothing was opened",
            ));
        };
        let Some(own) = &self.own else {
            return Err(Error::new(
                ErrorCode::Unsupported,
                "this session is not on a desktop of the agent's own",
            ));
        };
        let start = own.opened.next();
        let before = window_list::made(&self.desktop)?.len();
        let (find, places) = (target.clone(), own.places.clone());
        let variables = own.entering(start);
        let mark = own.room.mark.clone();
        let (started, program) = open::in_time(
            self.request,
            move || {
                let launch = open::resolve(&find, names, &places)?;
                if runs_elsewhere(&launch) {
                    return Err(on_theirs(&launch));
                }
                Ok(launch)
            },
            move |launch| Ok((open::launch(launch, &variables)?, launch.program.clone())),
        )?;
        let file = program.file_name().unwrap_or_default().to_string_lossy();
        let id = started.id;
        if let Some(own) = &mut self.own {
            own.opened.note(name, &file, id);
        }
        let (until, mut over) = (Instant::now() + HANDS_OVER, None);
        while Instant::now() < until {
            started.runs(Duration::ZERO)?;
            if window_list::made(&self.desktop)?.len() > before {
                return Ok(());
            }
            if marked::of(&mark, Some(start)).is_empty() {
                // A window can come from a program of an earlier start.
                let since = *over.get_or_insert_with(Instant::now);
                if since.elapsed() >= HANDS_OVER / 2 {
                    return Err(ended(&program));
                }
            }
            sleep(LOOK);
        }
        Ok(())
    }

    /// What `Platform::started` answers there, and None on the person's.
    pub(crate) fn started_own(&self, name: Option<&str>) -> Option<Started> {
        let own = self.own.as_ref()?;
        let started = own.opened.started(name, &own.room.mark)?;
        // The window of the notifications is not one that the app opened.
        let alone = started.alone && self.notices_listed().is_none();
        Some(Started { alone, ..started })
    }
}

/// What is said of an app that runs on the person's desktop.
fn on_theirs(launch: &Launch) -> Error {
    Error::new(
        ErrorCode::Refused,
        format!(
            "`{}` runs already outside the agent's own desktop, and an app that allows one copy \
             of itself would open its window there, in front of the person; nothing was started. \
             Ask the person to close it, or work in theirs with --desktop person",
            printable(&launch.program.to_string_lossy())
        ),
    )
}

/// What is said of an app that ended and left no window.
fn ended(program: &Path) -> Error {
    Error::new(
        ErrorCode::Refused,
        format!(
            "`{}` was started on the agent's own desktop and ended at once with no window there: \
             it may have handed over to a copy of itself that runs elsewhere, on the person's \
             desktop or another agent's. Ask the person whether a window came to theirs",
            printable(&program.to_string_lossy())
        ),
    )
}
