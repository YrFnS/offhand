//! Reads one line of the timing log back into a record, and refuses a line
//! that is not one: what does not parse as JSON, a record of another kind
//! or format, a key that is missing, unknown or of the wrong type, and a
//! word that is not one of the fixed lists. So what `offhand replay` prints
//! of a record is numbers and those words, whatever the file holds.

use std::str::FromStr;

use offhand_core::brain::Tokens;
use offhand_core::desktop::Desktop;
use offhand_core::error::ErrorCode;
use offhand_core::modes::Mode;
use offhand_core::session::RealInput;
use serde_json::{Map, Value};

use super::{FORMAT, MODELS};

/// The longest `run` mark a record may hold.
const RUN_CHARS: usize = 40;

/// What became of a reply.
pub const TOOK: [&str; 4] = ["nothing", "lines", "done", "fail"];

/// What the look after a `done` found.
pub const CHECKS: [&str; 4] = ["same", "ticking", "changed", "unread"];

/// What the look after a batch saw, as `offhand act` says it.
pub const SCREENS: [&str; 5] = ["not_looked", "already", "changed", "unchanged", "unknown"];

/// How a run ends, as its `--json` says it.
pub const STATES: [&str; 10] = [
    "done",
    "failed",
    "max_steps",
    "max_time",
    "no_progress",
    "no_command",
    "needs_confirm",
    "stopped",
    "paused",
    "model",
];

/// The command names of the grammar.
pub const COMMANDS: [&str; 18] = [
    "click", "move", "drag", "scroll", "type", "set", "key", "focus", "toggle", "check", "uncheck",
    "expand", "collapse", "select", "window", "open", "wait", "confirm",
];

/// Every stable error code; `code` stops the build when core gains one.
pub const CODES: [ErrorCode; 10] = [
    ErrorCode::InvalidArgs,
    ErrorCode::InvalidCommand,
    ErrorCode::InvalidConfig,
    ErrorCode::Io,
    ErrorCode::NeedsConfirm,
    ErrorCode::NeedsDrive,
    ErrorCode::PermissionMissing,
    ErrorCode::Refused,
    ErrorCode::StaleRef,
    ErrorCode::Unsupported,
];

/// The code a record holds for `code`. A test holds `CODES` to it, and
/// listing every variant here makes a new code stop the build.
pub const fn code(code: ErrorCode) -> &'static str {
    match code {
        ErrorCode::InvalidArgs
        | ErrorCode::InvalidCommand
        | ErrorCode::InvalidConfig
        | ErrorCode::Io
        | ErrorCode::NeedsConfirm
        | ErrorCode::NeedsDrive
        | ErrorCode::PermissionMissing
        | ErrorCode::Refused
        | ErrorCode::StaleRef
        | ErrorCode::Unsupported => code.as_str(),
    }
}

/// One record of the log: the run it belongs to, and what it says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub run: String,
    pub kind: Kind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    Start(Start),
    Step(StepRecord),
    End(EndRecord),
}

/// How a run was made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Start {
    pub mode: Mode,
    pub desktop: Desktop,
    pub model: &'static str,
    /// Whether an auto run might use real input as it started.
    pub real_input: Option<&'static str>,
}

/// One step: what became of its reply, and its times.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepRecord {
    pub step: u64,
    pub took: &'static str,
    pub commands: Vec<&'static str>,
    pub ran: Option<u64>,
    pub stopped: Option<&'static str>,
    pub screen: Option<&'static str>,
    pub check: Option<&'static str>,
    pub times: Times,
    /// What its replies cost, where their service counted that.
    pub tokens: Option<Tokens>,
}

/// How a run ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EndRecord {
    pub state: &'static str,
    pub steps: u64,
    pub last_look: Option<u64>,
    /// The same as it ended.
    pub real_input: Option<&'static str>,
}

/// The times of one step, in microseconds; None for a part that did not
/// happen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Times {
    pub observe: u64,
    pub transport: Option<u64>,
    pub inference: u64,
    pub dispatch: Option<u64>,
    pub response: Option<u64>,
}

/// The record `line` holds, or why it holds none.
pub fn parse(line: &str) -> Result<Record, String> {
    let value: Value =
        serde_json::from_str(line).map_err(|error| format!("it is not JSON: {error}"))?;
    let Value::Object(object) = value else {
        return Err("it is not a JSON object".to_owned());
    };
    let mut fields = Fields(object);
    let kind = fields.text("record")?;
    let run = fields.text("run")?;
    if run.is_empty()
        || run.len() > RUN_CHARS
        || !run
            .bytes()
            .all(|byte| byte.is_ascii_digit() || byte == b'-')
    {
        return Err(format!(
            "`run` is not a mark of digits and `-`, at most {RUN_CHARS} long"
        ));
    }
    let kind = match kind.as_str() {
        "start" => {
            let format = fields.number("format")?;
            if format != FORMAT {
                return Err(format!(
                    "it is in format {format}, and this offhand reads format {FORMAT}"
                ));
            }
            Kind::Start(Start {
                mode: fields.parsed("mode")?,
                desktop: fields.parsed("desktop")?,
                model: fields.word("model", &MODELS)?,
                real_input: fields.real_input()?,
            })
        }
        "step" => Kind::Step(step(&mut fields)?),
        "end" => Kind::End(EndRecord {
            state: fields.word("state", &STATES)?,
            steps: fields.number("steps")?,
            last_look: fields.maybe_number("last_look_us")?,
            real_input: fields.real_input()?,
        }),
        _ => return Err("`record` is not start, step or end".to_owned()),
    };
    match fields.0.keys().next() {
        Some(key) if key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') => {
            Err(format!("it holds a key no record has: `{key}`"))
        }
        Some(_) => Err("it holds a key no record has".to_owned()),
        None => Ok(Record { run, kind }),
    }
}

fn step(fields: &mut Fields) -> Result<StepRecord, String> {
    let step = fields.number("step")?;
    let took = fields.word("took", &TOOK)?;
    let Value::Array(names) = fields.take("commands")? else {
        return Err("`commands` is not a list".to_owned());
    };
    let commands = names
        .iter()
        .map(|name| known(name.as_str(), &COMMANDS))
        .collect::<Option<Vec<_>>>()
        .ok_or("`commands` holds a name that is no command of the grammar")?;
    let codes = CODES.map(code);
    Ok(StepRecord {
        step,
        took,
        commands,
        ran: fields.maybe_number("ran")?,
        stopped: fields.maybe_word("stopped", &codes)?,
        screen: fields.maybe_word("screen", &SCREENS)?,
        check: fields.maybe_word("check", &CHECKS)?,
        times: Times {
            observe: fields.number("observe_us")?,
            transport: fields.maybe_number("transport_us")?,
            inference: fields.number("inference_us")?,
            dispatch: fields.maybe_number("dispatch_us")?,
            response: fields.maybe_number("response_us")?,
        },
        tokens: fields.tokens()?,
    })
}

/// The entry of `words` that `text` is.
fn known(text: Option<&str>, words: &[&'static str]) -> Option<&'static str> {
    let text = text?;
    words.iter().copied().find(|word| *word == text)
}

/// The keys of a record not taken yet.
struct Fields(Map<String, Value>);

impl Fields {
    fn take(&mut self, key: &str) -> Result<Value, String> {
        self.0
            .remove(key)
            .ok_or_else(|| format!("`{key}` is missing"))
    }

    fn text(&mut self, key: &str) -> Result<String, String> {
        let value = self.take(key)?;
        let text = value.as_str().map(str::to_owned);
        text.ok_or_else(|| format!("`{key}` is not a text"))
    }

    fn number(&mut self, key: &str) -> Result<u64, String> {
        self.take(key)?
            .as_u64()
            .ok_or_else(|| format!("`{key}` is not a whole number of 0 or more"))
    }

    fn maybe_number(&mut self, key: &str) -> Result<Option<u64>, String> {
        let value = self.take(key)?;
        if value.is_null() {
            return Ok(None);
        }
        let number = value.as_u64().map(Some);
        number.ok_or_else(|| format!("`{key}` is neither null nor a whole number of 0 or more"))
    }

    fn word(&mut self, key: &str, words: &[&'static str]) -> Result<&'static str, String> {
        let value = self.take(key)?;
        known(value.as_str(), words).ok_or_else(|| format!("`{key}` is not one of its words"))
    }

    fn maybe_word(
        &mut self,
        key: &str,
        words: &[&'static str],
    ) -> Result<Option<&'static str>, String> {
        let value = self.take(key)?;
        if value.is_null() {
            return Ok(None);
        }
        let word = known(value.as_str(), words).map(Some);
        word.ok_or_else(|| format!("`{key}` is neither null nor one of its words"))
    }

    /// The one key a record may leave out: only an auto run has it.
    fn real_input(&mut self) -> Result<Option<&'static str>, String> {
        let there = self.0.contains_key("real_input");
        there
            .then(|| self.word("real_input", &RealInput::WORDS))
            .transpose()
    }

    /// The two keys a step may leave out, and then both: only one whose
    /// replies were counted has them.
    fn tokens(&mut self) -> Result<Option<Tokens>, String> {
        let counted = ["input_tokens", "output_tokens"];
        if !counted.iter().any(|key| self.0.contains_key(*key)) {
            return Ok(None);
        }
        let [input, output] = counted.map(|key| self.number(key));
        Ok(Some(Tokens {
            input: input?,
            output: output?,
        }))
    }

    fn parsed<T: FromStr>(&mut self, key: &str) -> Result<T, String> {
        let value = self.take(key)?;
        let parsed = value.as_str().and_then(|text| text.parse().ok());
        parsed.ok_or_else(|| format!("`{key}` is not one of its words"))
    }
}
