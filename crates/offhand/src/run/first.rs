//! The person's yes before a run sends what is on the screen to a service
//! for the first time.
//!
//! A run with a harness or an endpoint sends the text of its window, and a
//! picture where the config file turns pictures on, to whoever answers as
//! its model. Before the first of it goes to a service, the person at the
//! machine is asked by offhand's own question (`Platform::confirm`, the
//! dialog of the gate's question), which names the service. Only they
//! answer it: no option, no setting, no variable and no line of a model or
//! an agent does. A run with a script, and one that asks nobody, sends
//! nothing and asks nothing.
//!
//! A yes is kept, one line of JSON for each service, in `services.jsonl` in
//! `.offhand` in the home folder (`config_file::services`): `{"host":…}`
//! for an endpoint, by the host its address names and the port where one
//! is written, and `{"harness":…}` for a harness, by its name. Another
//! model at the same host is the same service. A no is not kept, and
//! neither is a question that got no answer: nothing is sent, and the next
//! run asks again.
//!
//! No option and no setting names that file. A program that runs as the
//! person can write it, as it can write any file of theirs, so the question
//! holds an agent that has only offhand, and no other (`docs/limits.md`).
//! On Linux and macOS it is made for the person alone, and one that others
//! can write to is not believed.

use std::fs::{File, OpenOptions};
use std::io::{self, Read as _, Write as _};
use std::path::Path;
use std::time::Duration;

use offhand_core::config::{self, Config, HarnessName};
use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::{Answer, Platform};
use offhand_core::text::quote;
use serde_json::{Value, json};

use crate::config_file;

/// The most bytes of the file that are read: far more than the services a
/// person names take.
const FILE_BYTES_MOST: u64 = 1 << 20;

/// What a run that could not ask says to do.
const WHERE: &str = "The first run with a service must be started where the person at the machine \
                     can answer offhand's question";

/// Who gets what is on the screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Service {
    /// An endpoint, by the host its address names, with the port where one
    /// is written, and the model that is asked for there.
    Host { host: String, model: String },
    /// A harness of the person's, which sends it on.
    Harness(HarnessName),
}

impl Service {
    /// The service `settings` name. None when they name none.
    pub(super) fn of(settings: &config::Harness) -> Option<Self> {
        if let Some(host) = settings.place() {
            let model = settings.endpoint().2.to_owned();
            return Some(Self::Host { host, model });
        }
        match settings.name {
            HarnessName::Claude | HarnessName::Codex | HarnessName::Opencode => {
                Some(Self::Harness(settings.name))
            }
            HarnessName::None
            | HarnessName::OpenaiCompatible
            | HarnessName::Anthropic
            | HarnessName::Vendor => None,
        }
    }

    /// Its line in the file: what makes it the same service, and no more.
    fn record(&self) -> Value {
        match self {
            Self::Host { host, .. } => json!({ "host": host }),
            Self::Harness(name) => json!({ "harness": name.word() }),
        }
    }

    /// It in the words of a question or an error. The host and the model
    /// are the config file's, which is not offhand's own text: each is in
    /// quotes that nothing in it can end, and cut to `chars`.
    fn named(&self, chars: usize) -> String {
        match self {
            Self::Host { host, model } => format!(
                "the host {} (model {})",
                quote(host, chars),
                quote(model, chars)
            ),
            Self::Harness(name) => format!(
                "your harness {}, which sends it on to the service it is signed in to",
                quote(name.word(), chars)
            ),
        }
    }
}

/// The words the person reads. offhand's own come first, and the service
/// is on a line of its own.
fn question(service: &Service, wait: Duration, chars: usize) -> String {
    let seconds = wait.as_millis().div_ceil(1000);
    format!(
        "offhand is about to send what is on your screen to a service it has not sent to \
         before, and needs your yes first.\n\
         It goes to {}.\n\
         Send it there, in this run and in every later one?\n\
         No answer within {seconds} s means no.\n\n\
         At each step of a task the text of the window it is about goes there, and a picture of \
         it where your config file turns pictures on. offhand asks again before it sends to \
         another service.",
        service.named(chars)
    )
}

/// Whether nobody but the person can write to `file`, so that what it
/// holds is theirs. On Windows what is in the home folder is theirs alone
/// already.
#[cfg(unix)]
fn theirs_alone(file: &File) -> bool {
    use std::os::unix::fs::PermissionsExt as _;
    file.metadata()
        .is_ok_and(|held| held.permissions().mode() & 0o022 == 0)
}

#[cfg(not(unix))]
const fn theirs_alone(_: &File) -> bool {
    true
}

/// Whether the file at `kept` holds the person's yes to `service`. A line
/// that is no record of a service says nothing, and neither does a file
/// that cannot be read.
fn said(kept: &Path, service: &Service) -> bool {
    let Ok(file) = File::open(kept) else {
        return false;
    };
    let mut text = String::new();
    if !theirs_alone(&file)
        || file
            .take(FILE_BYTES_MOST)
            .read_to_string(&mut text)
            .is_err()
    {
        return false;
    }
    let record = service.record();
    text.lines()
        .any(|line| serde_json::from_str::<Value>(line).is_ok_and(|line| line == record))
}

/// Keeps the person's yes to `service` in the file at `kept`, in one write.
pub(super) fn remember(kept: &Path, service: &Service) -> io::Result<()> {
    if said(kept, service) {
        return Ok(());
    }
    let folder = kept.parent().unwrap_or(Path::new(""));
    crate::agents::make(folder).map_err(|error| io::Error::other(error.message))?;
    let mut options = OpenOptions::new();
    options.create(true).append(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let line = format!("{}\n", service.record());
    options.open(kept)?.write_all(line.as_bytes())
}

/// Lets a run send what is on the screen to `service`: at once when the
/// file of the kept yeses holds the person's to it, and else after their
/// yes to the question, which is then kept there. Anything but a yes is
/// `needs_confirm`, nothing was sent, and nothing is kept. With no place to
/// keep it, a yes is for this run.
pub(super) fn allowed(
    service: &Service,
    config: &Config,
    platform: &mut dyn Platform,
) -> Result<(), Error> {
    let kept = config_file::services();
    if kept.as_deref().is_some_and(|kept| said(kept, service)) {
        return Ok(());
    }
    let wait = Duration::from_millis(u64::from(config.safety.confirm_millis));
    let to = service.named(config.safety.confirm_chars);
    let refused = |why: String| Error::new(ErrorCode::NeedsConfirm, why);
    let unasked = |why: String| {
        refused(format!(
            "Nothing was sent to {to}: {why} whether what is on the screen may go there. {WHERE}."
        ))
    };
    if config.run.max_questions == 0 {
        return Err(unasked(
            "this run may put no question to the person (run.max_questions is 0), so they were \
             not asked"
                .to_owned(),
        ));
    }
    let question = question(service, wait, config.safety.confirm_chars);
    match platform.confirm(&question, wait) {
        Ok(Answer::Yes) => {}
        Ok(Answer::No) => {
            return Err(refused(format!(
                "The person at the machine said no to sending what is on the screen to {to}. \
                 Nothing was sent, and the next run asks again."
            )));
        }
        Ok(Answer::TimedOut) => {
            let millis = wait.as_millis();
            return Err(unasked(format!(
                "nobody at the machine answered within {millis} ms"
            )));
        }
        Err(error) => {
            return Err(unasked(format!(
                "the person at the machine could not be asked ({})",
                error.message
            )));
        }
    }
    let kept = kept.map(|kept| remember(&kept, service).map_err(|error| error.to_string()));
    if let Some(why) = kept
        .unwrap_or_else(|| Err("the system names no home folder".to_owned()))
        .err()
    {
        // The yes was given, so the run goes on.
        eprintln!("offhand: the yes was not kept, and the next run asks again: {why}");
    }
    Ok(())
}
