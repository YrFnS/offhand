//! Where the replies of a run come from, by its command line and its config
//! file.

use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::Path;

use offhand_core::brain::{Model, ModelError, Turn, is_plain};
use offhand_core::config::{self, Config};
use offhand_core::error::{Error, ErrorCode};

use super::first::Service;
use super::harness::Harness;
use super::own_key::OwnKey;
use crate::args::RunArgs;
use crate::step_log;
use crate::this_os;

/// What a run says that names no model.
const NO_MODEL: &str = "no model is set up yet: this build of offhand asks no model of its own. \
     Pass --script <file> to run the task with replies written by hand, one for each turn and a \
     line `---` between two";

/// Where the replies of a run come from.
pub(super) enum Asked<'a> {
    /// The file of replies the command line names.
    Script(&'a Path),
    /// The person's harness, which the config file names.
    Harness(Harness),
    /// The endpoint the config file names.
    OwnKey(OwnKey),
    /// Nobody: the config file names none, and the task is a plain command.
    Nobody,
}

impl<'a> Asked<'a> {
    /// The script `args` names; with none the endpoint or the harness that
    /// `harness.name` names, the harness looked for in the folders of `path`
    /// and the endpoint's key taken from `key` or from the system's key store;
    /// and with neither nobody, which is an error unless the task needs no
    /// model.
    pub(super) fn of(
        args: &'a RunArgs,
        config: &Config,
        path: Option<&OsStr>,
        key: &dyn Fn(&str) -> Option<OsString>,
    ) -> Result<Self, Error> {
        if let Some(script) = &args.script {
            return Ok(Self::Script(script));
        }
        // The key is read only when the endpoint is the one asked.
        let stored = |place: &str| this_os::keys::stored(config, place);
        if let Some(endpoint) = OwnKey::new(&config.harness, key, &stored) {
            return Ok(Self::OwnKey(endpoint));
        }
        match Harness::new(&config.harness, path) {
            Some(harness) => Ok(Self::Harness(harness)),
            None if config.run.plain_commands && is_plain(&args.task) => Ok(Self::Nobody),
            None => Err(Error::new(ErrorCode::Unsupported, NO_MODEL)),
        }
    }

    /// The service that what is on the screen goes to, as `settings` name
    /// it. None for a run that asks no service.
    pub(super) fn service(&self, settings: &config::Harness) -> Option<Service> {
        match self {
            Self::Harness(_) | Self::OwnKey(_) => Service::of(settings),
            Self::Script(_) | Self::Nobody => None,
        }
    }

    /// The model to ask, and its word in the timing log. `scripted` makes the
    /// one of a script from its text.
    pub(super) fn model<'m, M: Model + 'm>(
        self,
        scripted: impl FnOnce(&str) -> M,
        config: &Config,
    ) -> Result<(Box<dyn Model + 'm>, &'static str), Error> {
        let word = config.harness.name.word();
        Ok(match self {
            Self::Script(script) => {
                let replies = fs::read_to_string(script).map_err(|error| {
                    let script = script.display();
                    Error::new(
                        ErrorCode::Io,
                        format!("reading the script {script}: {error}"),
                    )
                })?;
                (Box::new(scripted(&replies)), step_log::MODEL)
            }
            Self::Harness(harness) => (Box::new(harness), word),
            Self::OwnKey(endpoint) => (Box::new(endpoint), word),
            Self::Nobody => (Box::new(Nobody), word),
        })
    }
}

/// The model of a run that has none, asked when the plain command its task is
/// did not run.
struct Nobody;

impl Model for Nobody {
    fn reply(&mut self, _: &Turn<'_>, _: &mut dyn FnMut() -> bool) -> Result<String, ModelError> {
        Err(ModelError::Final(NO_MODEL.to_owned()))
    }
}
