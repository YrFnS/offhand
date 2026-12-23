//! The `[agents]` settings: where the agents on this computer keep the list
//! of each other (see `agents`).

use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::error::{Error, ErrorCode};

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Agents {
    /// The folder of the list. Agents see each other, keep off each
    /// other's windows and can be stopped with `offhand stop` only when
    /// they share it, and a session that cannot use it runs no line that
    /// acts. A relative path is taken from `.offhand` in the home folder.
    /// Not empty.
    pub folder: PathBuf,
}

impl Default for Agents {
    fn default() -> Self {
        Self {
            folder: PathBuf::from("agents"),
        }
    }
}

impl Agents {
    /// Fails when `folder` names no folder. The error names the setting.
    pub(super) fn check(&self) -> Result<(), Error> {
        if self.folder.as_os_str().is_empty() {
            return Err(Error::new(
                ErrorCode::InvalidConfig,
                "agents.folder must name a folder",
            ));
        }
        Ok(())
    }

    /// Makes a relative `folder` whole, from `shared`, the folder every
    /// program of the person sees alike. With none it stays as it is, and
    /// `whole` refuses it.
    pub fn settle(&mut self, shared: Option<&Path>) {
        if let (true, Some(shared)) = (self.folder.is_relative(), shared) {
            self.folder = shared.join(&self.folder);
        }
    }

    /// The folder, once it is whole. One that depends on where a program
    /// was started would be another list for each.
    pub fn whole(&self) -> Result<&Path, Error> {
        if self.folder.is_absolute() {
            return Ok(&self.folder);
        }
        Err(Error::new(
            ErrorCode::Io,
            format!(
                "agents.folder is the relative path {}, and the system names no home folder to \
                 take it from",
                self.folder.display()
            ),
        ))
    }
}
