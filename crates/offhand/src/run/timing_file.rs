//! The file one run appends its step timing log to (see `step_log`), while
//! `timing.log` is on.

use std::fs::{File, OpenOptions};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use offhand_core::brain::{Ended, Step};
use offhand_core::config::TimingLog;
use offhand_core::desktop::Desktop;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::modes::Mode;
use offhand_core::session::RealInput;
use offhand_core::text::printable;
use serde_json::Value;

use crate::step_log;

/// The log of one run.
pub struct TimingFile {
    file: File,
    path: PathBuf,
    /// The mark of this run in each record.
    run: String,
    /// Why a record could not be written, for the first that could not.
    failed: Option<String>,
}

impl TimingFile {
    /// The log of a run with `settings`, or None while `timing.log` is off.
    /// A relative `timing.file` is taken from the folder of `config`, the
    /// config file that was read; with none, from the current folder.
    /// `io` when the file cannot be opened to append to, before the run
    /// reads any screen.
    pub fn open(settings: &TimingLog, config: Option<&Path>) -> Result<Option<Self>, Error> {
        if !settings.log {
            return Ok(None);
        }
        let folder = config
            .and_then(Path::parent)
            .unwrap_or_else(|| Path::new(""));
        let path = folder.join(&settings.file);
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .map_err(|error| {
                let path = path.display();
                Error::new(
                    ErrorCode::Io,
                    format!("opening the timing log {path} (timing.file): {error}"),
                )
            })?;
        // Before 1970 a clock is wrong, and 0 still tells this run apart by
        // its process.
        let since = SystemTime::now().duration_since(UNIX_EPOCH);
        let millis = since.map_or(0, |since| since.as_millis());
        let run = format!("{millis}-{}", std::process::id());
        Ok(Some(Self {
            file,
            path,
            run,
            failed: None,
        }))
    }

    /// `model` is the run's model, one of `step_log::MODELS`, and `real` is
    /// whether an auto run may use real input.
    pub fn start(
        &mut self,
        mode: Mode,
        desktop: Desktop,
        model: &'static str,
        real: Option<&RealInput>,
    ) {
        let mut record = step_log::start(&self.run, mode, desktop);
        record["model"] = model.into();
        step_log::add_real_input(&mut record, real.map(RealInput::word));
        self.write(&record);
    }

    /// Step `number`, counted from 1.
    pub fn step(&mut self, number: usize, step: &Step) {
        let record = step_log::step(&self.run, number, step);
        self.write(&record);
    }

    /// `real` is as in `start`, once the person may have been asked.
    pub fn end(&mut self, ended: &Ended, steps: usize, real: Option<&RealInput>) {
        let mut record = step_log::end(&self.run, ended, steps);
        step_log::add_real_input(&mut record, real.map(RealInput::word));
        self.write(&record);
    }

    /// Appends `record` as one line, in one write, so the lines of two runs
    /// that share the file do not mix. A record that cannot be written
    /// stops no run: `failed` says so once the run has ended.
    fn write(&mut self, record: &Value) {
        let line = format!("{record}\n");
        if let Err(error) = self.file.write_all(line.as_bytes())
            && self.failed.is_none()
        {
            self.failed = Some(error.to_string());
        }
    }

    /// What to tell the person when a record could not be written.
    pub fn failed(&self) -> Option<String> {
        let error = self.failed.as_ref()?;
        Some(format!(
            "the timing log {} is missing records: {}",
            printable(&self.path.display().to_string()),
            printable(error)
        ))
    }
}
