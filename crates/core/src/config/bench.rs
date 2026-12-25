//! The `[bench]` settings.

use serde::Deserialize;

use crate::error::{Error, ErrorCode};

/// How `offhand bench` measures.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Bench {
    /// How many times each step is measured when `--runs` does not say. At
    /// least 1.
    pub runs: u32,
}

impl Default for Bench {
    fn default() -> Self {
        // Enough for one slow run to be no median, and a few seconds on a
        // window of a thousand elements.
        Self { runs: 5 }
    }
}

impl Bench {
    /// Fails when nothing would be measured. The error names the setting.
    pub(super) fn check(&self) -> Result<(), Error> {
        if self.runs == 0 {
            return Err(Error::new(
                ErrorCode::InvalidConfig,
                "bench.runs must be at least 1",
            ));
        }
        Ok(())
    }
}
