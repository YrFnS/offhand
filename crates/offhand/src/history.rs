//! The history of `offhand run`: the tasks that ended, for the person to look
//! at later, and `offhand history`, which lists and deletes them.
//!
//! It is off unless the person turns it on (`run.history`). Then each task
//! that ended is one line of JSON in `run.history_file`: when it ended, the
//! task and each new one in the person's words, the mode and the desktop, how
//! it ended, how many steps it took and how long. Nothing the model said and
//! nothing of the screen is in it, so neither is the reason a run ended for.
//! Only the person can read the file on Linux and macOS.
//!
//! A line that is no such record is not offhand's. The list passes it over and
//! says so, and a file that holds one is not deleted: the config file may name
//! another file of the person's by mistake.

use std::fs::{self, OpenOptions};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use offhand_core::config::Run;
use offhand_core::desktop::Desktop;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::modes::Mode;
use offhand_core::text::{printable, quote, visible};
use serde_json::{Value, json};

use crate::args::HistoryArgs;
use crate::config_file;

/// The most characters of a task that a line of the list shows. `--json`
/// holds the whole.
const TASK_CHARS: usize = 200;

/// A task that ended.
pub struct Finished<'a> {
    pub task: &'a str,
    /// See `Outcome::new_tasks`.
    pub new_tasks: &'a [(usize, String)],
    pub mode: Mode,
    pub desktop: Desktop,
    /// The state `--json` ends with (see `step_log::state`).
    pub state: &'a str,
    pub steps: usize,
    pub took: Duration,
}

/// Where the list is, for the config file `used`.
fn place(settings: &Run, used: Option<&Path>) -> PathBuf {
    let folder = used.and_then(Path::parent).unwrap_or(Path::new(""));
    folder.join(&settings.history_file)
}

/// Adds `task` to the list, when the person has one. That it could not be
/// added is told on standard error and changes nothing of the run.
pub fn add(settings: &Run, used: Option<&Path>, task: &Finished<'_>) {
    if !settings.history {
        return;
    }
    let file = place(settings, used);
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    let ended = now.map_or(0, |now| now.as_secs());
    if let Err(error) = append(&file, &record(ended, task)) {
        eprintln!(
            "offhand: the task was not added to the history {} (run.history_file): {}",
            printable(&file.display().to_string()),
            printable(&error.to_string())
        );
    }
}

/// `task` as a line of the list. `ended` is in seconds since 1970, UTC.
pub fn record(ended: u64, task: &Finished<'_>) -> Value {
    let new: Vec<&str> = task.new_tasks.iter().map(|(_, new)| new.as_str()).collect();
    json!({
        "ended": ended,
        "task": task.task,
        "new_tasks": new,
        "mode": task.mode.as_str(),
        "desktop": task.desktop.as_str(),
        "state": task.state,
        "steps": task.steps,
        "millis": u64::try_from(task.took.as_millis()).unwrap_or(u64::MAX),
    })
}

/// Appends `record` in one write, so that the lines of two runs do not mix.
fn append(file: &Path, record: &Value) -> io::Result<()> {
    let mut options = OpenOptions::new();
    options.create(true).append(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options
        .open(file)?
        .write_all(format!("{record}\n").as_bytes())
}

/// Whether `line` is a record of the list.
fn is_record(line: &Value) -> bool {
    line["ended"].is_u64()
        && line["millis"].is_u64()
        && line["steps"].is_u64()
        && line["new_tasks"].is_array()
        && ["task", "mode", "desktop", "state"]
            .iter()
            .all(|key| line[key].is_string())
}

/// The records of `file`, oldest first, and how many lines are none. None
/// when there is no file.
fn read(file: &Path) -> Result<Option<(Vec<Value>, usize)>, Error> {
    let bytes = match fs::read(file) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(failed("reading", file, &error)),
    };
    let lines = bytes.split(|byte| *byte == b'\n');
    let lines: Vec<&[u8]> = lines.filter(|line| !line.trim_ascii().is_empty()).collect();
    let read = lines.iter().filter_map(|line| {
        let line: Option<Value> = serde_json::from_slice(line).ok();
        line.filter(is_record)
    });
    let records: Vec<Value> = read.collect();
    let others = lines.len() - records.len();
    Ok(Some((records, others)))
}

fn failed(what: &str, file: &Path, error: &io::Error) -> Error {
    let file = file.display();
    Error::new(
        ErrorCode::Io,
        format!("{what} the history {file} (run.history_file): {error}"),
    )
}

/// `offhand history`: the text form and the JSON form of the list, or of its
/// being deleted.
pub fn run(args: &HistoryArgs) -> Result<(String, Value), Error> {
    let settings = config_file::load(args.config.as_deref())?.run;
    let file = place(
        &settings,
        config_file::used(args.config.as_deref()).as_deref(),
    );
    let shown = visible(&file.display().to_string());
    let read = read(&file)?;
    if args.delete {
        let Some((records, others)) = read else {
            return Ok((
                format!("there was no history to delete: {shown}\n"),
                json!({ "file": file.display().to_string(), "deleted": 0 }),
            ));
        };
        if others > 0 {
            return Err(Error::new(
                ErrorCode::Refused,
                format!(
                    "{} (run.history_file) holds {others} lines that are not of a history, so it \
                     may be another file of yours, and it was not deleted",
                    file.display()
                ),
            ));
        }
        fs::remove_file(&file).map_err(|error| failed("deleting", &file, &error))?;
        let count = records.len();
        return Ok((
            format!("deleted the history of {}: {shown}\n", tasks(count)),
            json!({ "file": file.display().to_string(), "deleted": count }),
        ));
    }
    let (records, others) = read.unwrap_or_default();
    Ok(list(&settings, &file, &records, others))
}

fn tasks(count: usize) -> String {
    match count {
        1 => "1 task".to_owned(),
        count => format!("{count} tasks"),
    }
}

/// The list of `records`, one line each, oldest first.
pub fn list(settings: &Run, file: &Path, records: &[Value], others: usize) -> (String, Value) {
    let shown = visible(&file.display().to_string());
    let mut text: String = records.iter().map(line).collect();
    if records.is_empty() {
        text.push_str(&format!("no task is in the history {shown}\n"));
    }
    if others > 0 {
        text.push_str(&format!("{others} lines of {shown} are not of a history\n"));
    }
    if !settings.history {
        text.push_str("new tasks are not added: run.history is off\n");
    }
    let data = json!({
        "file": file.display().to_string(),
        "on": settings.history,
        "tasks": records,
        "other_lines": others,
    });
    (text, data)
}

fn line(record: &Value) -> String {
    let word = |key: &str| visible(record[key].as_str().unwrap_or_default());
    let number = |key: &str| record[key].as_u64().unwrap_or_default();
    let steps = match number("steps") {
        1 => "1 step".to_owned(),
        steps => format!("{steps} steps"),
    };
    let quoted = |task: &Value| quote(task.as_str().unwrap_or_default(), TASK_CHARS);
    let mut tasks = quoted(&record["task"]);
    for new in record["new_tasks"].as_array().into_iter().flatten() {
        tasks.push_str(&format!(" then {}", quoted(new)));
    }
    format!(
        "{}  {}  {steps} in {} s  {}  {tasks}\n",
        moment(number("ended")),
        word("state"),
        number("millis").div_ceil(1000),
        word("mode"),
    )
}

/// `seconds` since 1970 as a day and a time, UTC. The days are counted in
/// eras of 400 years, each of which begins on a 1 March, so that the leap day
/// is the last of its year.
pub fn moment(seconds: u64) -> String {
    let (days, rest) = (seconds / 86_400 + 719_468, seconds % 86_400);
    let (era, day) = (days / 146_097, days % 146_097);
    let year = (day - day / 1_460 + day / 36_524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let month = (5 * day + 2) / 153;
    let date = day - (153 * month + 2) / 5 + 1;
    let (month, next) = if month < 10 {
        (month + 3, 0)
    } else {
        (month - 9, 1)
    };
    format!(
        "{:04}-{month:02}-{date:02} {:02}:{:02} UTC",
        era * 400 + year + next,
        rest / 3600,
        rest / 60 % 60
    )
}
