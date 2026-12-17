//! `offhand act`: parse the lines, pass each through the gate, then run them.

use std::fmt::Write as _;
use std::io::Read;

use offhand_core::actions::{Command, parse_batch};
use offhand_core::error::{Error, ErrorCode};
use offhand_core::modes::Mode;
use offhand_core::safety::{Decision, check};
use serde_json::{Value, json};

use crate::args::ActArgs;
use crate::config_file;

/// What a dry run would do, step by step.
pub struct Plan {
    mode: Mode,
    steps: Vec<(Command, Decision)>,
}

pub fn run(args: &ActArgs, stdin: &mut dyn Read) -> Result<Plan, Error> {
    let config = config_file::load(args.config.as_deref())?;
    let rules = config.risk_rules()?;
    let mode = args.mode.unwrap_or(config.default_mode);
    match mode {
        Mode::DryRun => {}
        Mode::Background | Mode::Drive => {
            return Err(Error::new(
                ErrorCode::Unsupported,
                format!(
                    "{} mode needs a platform backend, which this build does not have yet; use --mode dry-run",
                    mode.as_str()
                ),
            ));
        }
    }
    let text = if args.stdin {
        let mut text = String::new();
        stdin.read_to_string(&mut text).map_err(|error| {
            Error::new(ErrorCode::Io, format!("reading standard input: {error}"))
        })?;
        text
    } else {
        args.lines.join("\n")
    };
    // Windows tools often put a byte-order mark in front of piped text.
    let text = text.trim_start_matches('\u{feff}');
    let steps: Vec<_> = parse_batch(text, config.limits.batch_lines)?
        .into_iter()
        .map(|command| {
            // No snapshot exists in a dry run, so the gate judges the command alone.
            let decision = check(&command, None, &rules);
            (command, decision)
        })
        .collect();
    if steps.is_empty() {
        return Err(Error::new(
            ErrorCode::InvalidCommand,
            "no commands were given",
        ));
    }
    Ok(Plan { mode, steps })
}

impl Plan {
    pub fn to_text(&self) -> String {
        let mut text = format!(
            "{}: nothing was done\nno screen was read, so labels and password fields were not checked\n",
            self.mode.as_str()
        );
        for (command, decision) in &self.steps {
            // Writing to a String cannot fail.
            let _ = match decision {
                Decision::Allow => writeln!(text, "  allow    {command}"),
                Decision::Confirm(reason) => writeln!(text, "  confirm  {command}    ({reason})"),
            };
        }
        text
    }

    pub fn to_json(&self) -> Value {
        let steps: Vec<Value> = self
            .steps
            .iter()
            .map(|(command, decision)| match decision {
                Decision::Allow => json!({ "command": command.to_string(), "decision": "allow" }),
                Decision::Confirm(reason) => json!({
                    "command": command.to_string(),
                    "decision": "confirm",
                    "reason": reason,
                }),
            })
            .collect();
        // `screen_read` is false until a snapshot feeds the gate: the label and
        // password-field rules were not applied to these verdicts.
        json!({ "mode": self.mode.as_str(), "screen_read": false, "steps": steps })
    }
}
