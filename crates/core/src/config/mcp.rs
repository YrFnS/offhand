//! The `[mcp]` settings: what `offhand mcp --http` keeps on disk.

use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::error::{Error, ErrorCode};

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Mcp {
    /// The file that holds the token a client has to send. `offhand mcp
    /// --http` makes the token and the file when there is none, and takes it
    /// from there otherwise. A relative path is taken from `.offhand` in the
    /// home folder. Not empty.
    pub token_file: PathBuf,
}

impl Default for Mcp {
    fn default() -> Self {
        Self {
            token_file: PathBuf::from("mcp-token"),
        }
    }
}

impl Mcp {
    pub(super) fn check(&self) -> Result<(), Error> {
        if self.token_file.as_os_str().is_empty() {
            return Err(Error::new(
                ErrorCode::InvalidConfig,
                "mcp.token_file must name a file",
            ));
        }
        Ok(())
    }

    /// Makes a relative `token_file` whole, from `shared`, the folder every
    /// program of the person sees alike. With none it stays as it is, and
    /// `whole` refuses it.
    pub fn settle(&mut self, shared: Option<&Path>) {
        if let (true, Some(shared)) = (self.token_file.is_relative(), shared) {
            self.token_file = shared.join(&self.token_file);
        }
    }

    /// The file, once its path is whole. One that depends on where offhand
    /// was started could lie in a folder of anyone's.
    pub fn whole(&self) -> Result<&Path, Error> {
        if self.token_file.is_absolute() {
            return Ok(&self.token_file);
        }
        Err(Error::new(
            ErrorCode::Io,
            format!(
                "mcp.token_file is the relative path {}, and the system names no home folder to \
                 take it from",
                self.token_file.display()
            ),
        ))
    }
}
