//! `run_given` as the tests of a run call it: with nobody at a terminal, and
//! each with the parts of `Given` it needs.

use std::env;
use std::ffi::{OsStr, OsString};
use std::io::Write;

use offhand_core::brain::{Model, Scripted};
use offhand_core::config::Config;
use offhand_core::desktop::Desktop;
use offhand_core::error::Error;
use offhand_core::platform::Platform;

use super::first::{Service, remember};
use super::typed::Typed;
use super::{Given, Outcome, run_given};
use crate::args::RunArgs;
use crate::config_file::{self, services};

/// A run of the script its arguments name, which prints nothing as it goes:
/// the tests read the text from the outcome.
pub fn run_on<'p>(
    args: &RunArgs,
    screen: impl FnOnce(&Config, Desktop) -> Result<&'p mut dyn Platform, Error>,
) -> Result<Outcome, Error> {
    run_streamed(args, None, Scripted::from_text, screen)
}

pub fn run_streamed<'p, M: Model>(
    args: &RunArgs,
    out: Option<&mut dyn Write>,
    model: impl FnOnce(&str) -> M,
    screen: impl FnOnce(&Config, Desktop) -> Result<&'p mut dyn Platform, Error>,
) -> Result<Outcome, Error> {
    let path = env::var_os("PATH");
    run_asked(args, out, model, path.as_deref(), screen)
}

/// With `path` as the value of `PATH`.
pub(super) fn run_asked<'p, M: Model>(
    args: &RunArgs,
    out: Option<&mut dyn Write>,
    model: impl FnOnce(&str) -> M,
    path: Option<&OsStr>,
    screen: impl FnOnce(&Config, Desktop) -> Result<&'p mut dyn Platform, Error>,
) -> Result<Outcome, Error> {
    run_keyed(args, out, model, path, &|name| env::var_os(name), screen)
}

/// And with `key` as what gives the value of an environment variable.
pub(super) fn run_keyed<'p, M: Model>(
    args: &RunArgs,
    out: Option<&mut dyn Write>,
    model: impl FnOnce(&str) -> M,
    path: Option<&OsStr>,
    key: &dyn Fn(&str) -> Option<OsString>,
    screen: impl FnOnce(&Config, Desktop) -> Result<&'p mut dyn Platform, Error>,
) -> Result<Outcome, Error> {
    // What these runs are tests of comes after the person's yes to the
    // service they ask, so it is kept here: `first_tests` holds the question.
    let settings = config_file::load(args.config.as_deref()).map(|config| config.harness);
    if let (Ok(Some(service)), Some(kept)) = (settings.as_ref().map(Service::of), services()) {
        remember(&kept, &service).expect("a yes that is kept");
    }
    let typed = &Typed::nothing();
    let given = Given {
        out,
        typed,
        path,
        key,
    };
    run_given(args, given, model, screen)
}
