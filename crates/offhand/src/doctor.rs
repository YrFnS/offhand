//! `offhand doctor`: says whether offhand can work on this computer, and
//! what to do about each thing that is wrong. It changes nothing and reads
//! no window.
//!
//! `run` gathers the facts. `Report::of` turns them into the checks, in
//! their fixed order, with every word a person reads: it asks nothing of
//! the OS, so its text and JSON are frozen in golden files.

use std::env;
use std::time::Duration;

use offhand_core::config::Config;
use offhand_core::text::printable;
use serde_json::{Value, json};

use crate::args::DoctorArgs;
use crate::{config_file, this_os};

pub mod listing;
#[cfg(test)]
mod listing_tests;
#[cfg(test)]
mod pictures_tests;

pub use listing::DisplayServer;

/// What was found of the settings file.
pub enum ConfigFact {
    /// No file was named and none is in the OS config folder.
    Defaults,
    /// This file loads and validates.
    Loaded(String),
    /// The loader's error, which names the file and the key.
    Bad(String),
}

/// What the platform of this OS reported.
pub struct OsFacts {
    /// Whether the accessibility service answers; if not, the OS's words.
    pub screen: Result<(), String>,
    /// Whether acting on a window leaves it behind the one in front. None
    /// when it could not be asked.
    pub behind: Option<bool>,
    /// Whether the watch on the stop key started. None when it was not
    /// tried.
    pub watch: Option<Result<(), String>>,
    /// Whether offhand runs as administrator. None when the OS will not say.
    pub elevated: Option<bool>,
}

pub struct Facts {
    pub config: ConfigFact,
    /// `safety.stop_key` as the settings give it.
    pub stop_key: String,
    /// None when this build has no platform for this OS.
    pub os: Option<OsFacts>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Status {
    Ok,
    Problem,
    Unknown,
}

impl Status {
    const fn word(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Problem => "problem",
            Self::Unknown => "unknown",
        }
    }
}

struct Check {
    name: &'static str,
    status: Status,
    /// One sentence.
    says: String,
    /// What the person can do. A check that is not `ok` has one.
    fix: Option<&'static str>,
}

fn ok(name: &'static str, says: impl Into<String>) -> Check {
    Check {
        name,
        status: Status::Ok,
        says: says.into(),
        fix: None,
    }
}

fn problem(name: &'static str, says: impl Into<String>, fix: &'static str) -> Check {
    Check {
        name,
        status: Status::Problem,
        says: says.into(),
        fix: Some(fix),
    }
}

fn unknown(name: &'static str, says: &str, fix: &'static str) -> Check {
    Check {
        name,
        status: Status::Unknown,
        says: says.to_owned(),
        fix: Some(fix),
    }
}

/// A check nothing was run for, because this OS has no platform.
fn no_platform(name: &'static str) -> Check {
    unknown(
        name,
        "not checked, because offhand does not support this operating system yet",
        "Nothing to do here until the platform line says ok.",
    )
}

/// A check that needs the accessibility service, which did not answer.
fn no_service(name: &'static str) -> Check {
    unknown(
        name,
        "not checked, because the accessibility service did not answer",
        "Fix the screen reading line first, then run `offhand doctor` again.",
    )
}

const CONFIG: &str = "config";
const PLATFORM: &str = "platform";
const SCREEN: &str = "screen reading";
const BEHIND: &str = "acting behind the front window";
const STOP_KEY: &str = "stop key";
const ADMIN: &str = "administrator windows";

/// The first check: what was found of the settings file.
fn config_check(fact: &ConfigFact) -> Check {
    match fact {
        ConfigFact::Defaults => ok(
            CONFIG,
            "there is no settings file, so the defaults are in use",
        ),
        ConfigFact::Loaded(path) => ok(
            CONFIG,
            format!("the settings file {path} loads and every setting in it is valid"),
        ),
        ConfigFact::Bad(error) => problem(
            CONFIG,
            error,
            "Correct the setting this names, or delete its line to get the default. The \
             checks below ran with the defaults.",
        ),
    }
}

/// The checks, in the order they are printed.
pub struct Report(Vec<Check>);

impl Report {
    pub fn of(facts: &Facts) -> Self {
        let config = config_check(&facts.config);
        let Some(os) = &facts.os else {
            let platform = problem(
                PLATFORM,
                "this build of offhand cannot read or act on this operating system yet",
                "Use offhand on Windows, the one system it works on today. Nothing on this \
                 computer needs fixing.",
            );
            let unchecked = [SCREEN, BEHIND, STOP_KEY, ADMIN].map(no_platform);
            return Self([config, platform].into_iter().chain(unchecked).collect());
        };
        let platform = ok(
            PLATFORM,
            "this build of offhand can read and act on this operating system",
        );
        let screen = match &os.screen {
            Ok(()) => ok(
                SCREEN,
                "the accessibility service of this system answers, so offhand can read what \
                 windows show",
            ),
            Err(error) => problem(
                SCREEN,
                format!("the accessibility service of this system did not answer: {error}"),
                "Restart the computer and run `offhand doctor` again. offhand reads windows \
                 through the service that screen readers use (UI Automation on Windows); if it \
                 still does not answer, the system needs repair, not offhand.",
            ),
        };
        let behind = match os.behind {
            Some(true) => ok(
                BEHIND,
                "offhand can act on a window that is behind others and leave it there",
            ),
            Some(false) => problem(
                BEHIND,
                "the system would not turn off the setting that brings a window to the front \
                 when something acts on it",
                "offhand still acts on the window that is in front. Before it acts on another \
                 window, bring that window to the front yourself.",
            ),
            None => no_service(BEHIND),
        };
        let key = &facts.stop_key;
        let stop_key = match &os.watch {
            Some(Ok(())) => ok(
                STOP_KEY,
                format!("offhand can watch for `{key}`, the key that stops it"),
            ),
            Some(Err(error)) => problem(
                STOP_KEY,
                format!("offhand cannot watch for `{key}`, the key that stops it: {error}"),
                "Set safety.stop_key in the settings file to a named key such as esc or f12, a \
                 letter from a to z or a digit.",
            ),
            None => no_service(STOP_KEY),
        };
        let admin = match os.elevated {
            Some(false) => ok(
                ADMIN,
                "offhand does not run as administrator, so it cannot read the windows of \
                 programs that do, and it does not see the stop key while one of them is in front",
            ),
            Some(true) => ok(
                ADMIN,
                "offhand runs as administrator, so it can also read and act on programs that \
                 do, which is more than most uses need",
            ),
            None => unknown(
                ADMIN,
                "the system would not say whether offhand runs as administrator",
                "If offhand cannot read a window, check whether that window's program runs as \
                 administrator.",
            ),
        };
        Self(vec![config, platform, screen, behind, stop_key, admin])
    }

    fn count(&self, status: Status) -> usize {
        let has = |check: &&Check| check.status == status;
        self.0.iter().filter(has).count()
    }

    /// How many checks found something wrong. Any makes the command fail.
    pub fn problems(&self) -> usize {
        self.count(Status::Problem)
    }

    /// One line per check, one more under each that is not `ok`, and a
    /// last line that sums up. Text that came from a file or the OS cannot
    /// end its line.
    pub fn to_text(&self) -> String {
        let mut text = String::new();
        for check in &self.0 {
            let (word, says) = (check.status.word(), printable(&check.says));
            text += &format!("{word:<7}  {}: {says}\n", check.name);
            if let Some(fix) = check.fix {
                text += &format!("         {fix}\n");
            }
        }
        text += &match self.problems() {
            0 => "no problems found".to_owned(),
            1 => "1 problem found".to_owned(),
            several => format!("{several} problems found"),
        };
        text += &match self.count(Status::Unknown) {
            0 => "\n".to_owned(),
            1 => "; 1 check could not be made\n".to_owned(),
            several => format!("; {several} checks could not be made\n"),
        };
        text
    }

    pub fn to_json(&self) -> Value {
        let checks: Vec<Value> = self
            .0
            .iter()
            .map(|check| {
                json!({
                    "name": check.name,
                    "status": check.status.word(),
                    "message": check.says,
                    "fix": check.fix,
                })
            })
            .collect();
        json!({
            "checks": checks,
            "problems": self.problems(),
            "unknown": self.count(Status::Unknown),
        })
    }
}

/// `text` with the person's home folder written as `~`, so a report can be
/// shared without their account name in it.
// shortcut: matches the folder only as the environment spells it (case and
// slashes); compare path by path once a report shows a path spelled otherwise.
pub fn tilde(text: &str, home: Option<&str>) -> String {
    // A home of `/` would turn every slash into `~`.
    let Some(home) = home.filter(|home| home.len() > 1) else {
        return text.to_owned();
    };
    let (mut shown, mut rest) = (String::new(), text);
    while let Some(at) = rest.find(home) {
        let after = &rest[at + home.len()..];
        // `/home/al` is not the start of `/home/alice`.
        let whole = after.is_empty() || after.starts_with(['/', '\\']);
        shown.push_str(&rest[..at]);
        shown.push_str(if whole { "~" } else { home });
        rest = after;
    }
    shown + rest
}

/// Looks at this computer and reports. Nothing here changes it.
pub fn run(args: &DoctorArgs) -> Report {
    let home = env::var(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).ok();
    let shown = |text: &str| tilde(text, home.as_deref());
    let explicit = args.config.as_deref();
    let (config, fact) = match config_file::load(explicit) {
        Ok(config) => {
            let fact = config_file::used(explicit).map_or(ConfigFact::Defaults, |path| {
                ConfigFact::Loaded(shown(&path.display().to_string()))
            });
            (config, fact)
        }
        Err(error) => (Config::default(), ConfigFact::Bad(shown(&error.message))),
    };
    let request = Duration::from_millis(u64::from(config.limits.request_millis));
    // On Linux the report is of the display server, the accessibility bus
    // and what acting needs of the X server.
    if let Some(display) = this_os::display_server(request, config.safety.watched_key()) {
        return Report::of_linux(&fact, &display, &config.safety.stop_key);
    }
    Report::of(&Facts {
        config: fact,
        os: this_os::facts(request, config.safety.watched_key()),
        stop_key: config.safety.stop_key,
    })
}
