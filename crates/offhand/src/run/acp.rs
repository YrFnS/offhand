//! The Agent Client Protocol (ACP), version 1, with offhand as the client: the
//! person's harness as the model of a run, in one session that lasts as long as
//! the run. One protocol serves each harness that speaks it, and `HARNESSES`
//! says how the ones offhand knows are started. It was written from the
//! public specification of the protocol, at agentclientprotocol.com.
//!
//! Each message is one line of JSON-RPC 2.0 on the harness's standard input or
//! output. offhand sends three: `initialize`, `session/new` with an empty
//! folder and no MCP server, and `session/prompt` with a turn. The harness
//! answers each, and tells of the reply in `session/update` meanwhile. The
//! protocol has no place for a system prompt, so offhand's rules stand in front
//! of the first turn of a session, and rules that changed begin a new session.
//!
//! What a harness is for the loop is a model that answers with text, and ACP
//! has no way to take its own tools from it. So three things keep to that:
//!
//! - It is told by its own settings to use none, where it has such a setting
//!   (see `HARNESSES`).
//! - It is told that this client reads no file, writes none and runs no
//!   terminal for it.
//! - The first message that says it uses a tool or asks whether it may, and the
//!   first one this does not know, ends the program and the run, and no reply
//!   is taken from it. That is seen once the harness says so: a tool that it
//!   runs unasked has started by then, or has run.

use std::path::Path;
use std::process::Command;
use std::time::Duration;

use offhand_core::brain::ModelError;
use offhand_core::config::HarnessName;
use offhand_core::text::{shorten, visible};
use serde_json::{Value, json};

use super::codex::{Folder, fresh};
use super::kept::{Asking, Kept};

/// The version of the protocol.
const VERSION: u64 = 1;

/// What a `session/update` may tell that is no tool at work: the reply, the
/// model's thinking and its plan, the turn sent back, and what the harness
/// says of itself.
const PASSED_OVER: [&str; 8] = [
    "agent_thought_chunk",
    "user_message_chunk",
    "plan",
    "available_commands_update",
    "current_mode_update",
    "config_option_update",
    "session_info_update",
    "usage_update",
];

/// A harness that speaks the protocol, and how it is started.
#[derive(Debug)]
pub(super) struct Speaks {
    /// The name of its program.
    pub program: &'static str,
    args: &'static [&'static str],
    /// What it is told in its environment for this model, empty for its own
    /// choice: to use no tool.
    settings: fn(&str) -> (&'static str, String),
}

/// The harnesses offhand starts this way.
pub(super) const fn speaks(name: HarnessName) -> Option<Speaks> {
    match name {
        HarnessName::Opencode => Some(Speaks {
            program: "opencode",
            args: &["acp"],
            settings: opencode,
        }),
        HarnessName::None
        | HarnessName::Claude
        | HarnessName::Codex
        | HarnessName::OpenaiCompatible
        | HarnessName::Anthropic
        | HarnessName::Vendor => None,
    }
}

/// OpenCode takes settings from this variable, and they come before those of
/// every file: each of its tools, and each tool of an MCP server the person
/// gave it, is denied, nothing of the session is shared, and it does not
/// change its own version meanwhile.
fn opencode(model: &str) -> (&'static str, String) {
    let mut settings = json!({
        "permission": { "*": "deny" },
        "share": "disabled",
        "autoupdate": false,
    });
    if !model.is_empty() {
        settings["model"] = model.into();
    }
    ("OPENCODE_CONFIG_CONTENT", settings.to_string())
}

impl Speaks {
    /// Its program at `program`, asked for `model`, started in `folder`.
    pub fn command(&self, program: &Path, model: &str, folder: &Path) -> Command {
        let mut command = Command::new(program);
        let (variable, settings) = (self.settings)(model);
        command.args(self.args).env(variable, settings);
        command.current_dir(folder);
        command
    }
}

/// The program of a run and its session.
#[derive(Debug)]
struct Open {
    // Let go first: the folder is removed once the program has ended.
    program: Kept,
    folder: Folder,
    /// How many requests it was sent, which is the number of the last.
    requests: u64,
    /// The session, and the rules it began with.
    session: Option<(String, String)>,
}

/// A harness that is asked over the protocol.
#[derive(Debug, Default)]
pub(super) struct Acp {
    open: Option<Open>,
}

impl Acp {
    /// The reply to `said` under `rules`, in the session that answered last or
    /// in a new one, of the program `start` makes for a folder. `wait` and
    /// `stopped` are those of `Started::ask`. No program is kept after a reply
    /// that failed.
    pub fn reply(
        &mut self,
        start: &dyn Fn(&Path) -> Command,
        rules: &str,
        said: &str,
        wait: Duration,
        stopped: &mut dyn FnMut() -> bool,
    ) -> Result<String, ModelError> {
        let mut asking = Asking::new(wait, stopped);
        let running = self.open.take();
        // What it told since the last turn: of a tool, for one.
        let since = running.as_ref().and_then(|open| open.program.unasked());
        for line in since.iter().flatten() {
            told(&serde_json::from_slice(line).unwrap_or(Value::Null))?;
        }
        let mut open = match running.filter(|_| since.is_some()) {
            Some(open) => open,
            None => Open::new(start, &mut asking)?,
        };
        let reply = open.turn(rules, said, &mut asking)?;
        self.open = Some(open);
        Ok(reply)
    }
}

fn wrong(why: String) -> ModelError {
    ModelError::Final(why)
}

/// The text of the reply that `message` holds, none when it tells of anything
/// else that is passed over, or why no reply is taken any more.
fn told(message: &Value) -> Result<Option<&str>, ModelError> {
    let named = |text: &str| shorten(&visible(text), 40);
    let Some(method) = message["method"].as_str() else {
        // An answer, or a line that is no message.
        return Ok(None);
    };
    if !message["id"].is_null() {
        return Err(wrong(format!(
            "the harness asked for `{}`, which is for the use of a tool. offhand allows it none, \
             and it was ended",
            named(method)
        )));
    }
    if method != "session/update" {
        return Ok(None);
    }
    let update = &message["params"]["update"];
    let kind = update["sessionUpdate"].as_str().unwrap_or_default();
    if kind == "agent_message_chunk" {
        return Ok(update["content"]["text"].as_str());
    }
    if PASSED_OVER.contains(&kind) {
        return Ok(None);
    }
    Err(wrong(format!(
        "the harness told of `{}`, which offhand does not take: it allows the harness no tool, \
         and takes its message and nothing else from it. It was ended",
        named(kind)
    )))
}

impl Open {
    fn new(start: &dyn Fn(&Path) -> Command, asking: &mut Asking<'_>) -> Result<Self, ModelError> {
        let folder = Folder::new(&fresh("acp"))?;
        let mut open = Self {
            program: Kept::new(start(folder.path()))?,
            folder,
            requests: 0,
            session: None,
        };
        let client = json!({ "name": "offhand", "version": env!("CARGO_PKG_VERSION") });
        let can = json!({
            "fs": { "readTextFile": false, "writeTextFile": false },
            "terminal": false,
        });
        let hello = json!({
            "protocolVersion": VERSION,
            "clientCapabilities": can,
            "clientInfo": client,
        });
        let (answer, _) = open.request("initialize", &hello, asking)?;
        match answer["protocolVersion"].as_u64() {
            Some(VERSION) => Ok(open),
            other => Err(wrong(format!(
                "the harness speaks version {} of the Agent Client Protocol, and offhand speaks \
                 {VERSION}",
                other.map_or_else(|| "no".to_owned(), |other| other.to_string())
            ))),
        }
    }

    /// Sends a request, and gives its answer and the reply that was told of
    /// until then.
    fn request(
        &mut self,
        method: &str,
        params: &Value,
        asking: &mut Asking<'_>,
    ) -> Result<(Value, String), ModelError> {
        self.requests += 1;
        let id = self.requests;
        let request = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
        self.program.say(format!("{request}\n"));
        let mut text = String::new();
        loop {
            let line = self.program.line(asking)?;
            let Ok(mut message) = serde_json::from_slice::<Value>(&line) else {
                continue;
            };
            if message["method"].is_null() && message["id"] == id {
                if let Some(error) = message.get("error") {
                    // Its number and nothing else: any text may hold a secret.
                    let code = error["code"].as_i64();
                    let code = code.map_or_else(String::new, |code| format!(" {code}"));
                    return Err(wrong(format!(
                        "the harness answered `{method}` with the error{code}. offhand reads none \
                         of what it says of its errors: run the harness by hand to see them, and \
                         sign in to it there"
                    )));
                }
                return Ok((message["result"].take(), text));
            }
            text.extend(told(&message)?);
        }
    }

    /// One turn, in the session whose rules are `rules`.
    fn turn(
        &mut self,
        rules: &str,
        said: &str,
        asking: &mut Asking<'_>,
    ) -> Result<String, ModelError> {
        let block = |text: &str| json!({ "type": "text", "text": text });
        let mut prompt = Vec::new();
        let session = match self.session.take().filter(|(_, given)| given == rules) {
            Some((session, _)) => session,
            None => {
                let folder = self.folder.path().to_string_lossy();
                let params = json!({ "cwd": folder, "mcpServers": [] });
                let (answer, _) = self.request("session/new", &params, asking)?;
                let session = answer["sessionId"].as_str().ok_or_else(|| {
                    wrong("the harness began no session, though it said so".to_owned())
                })?;
                prompt.push(block(rules));
                session.to_owned()
            }
        };
        prompt.push(block(said));
        let params = json!({ "sessionId": session, "prompt": prompt });
        let (answer, reply) = self.request("session/prompt", &params, asking)?;
        // A reply that was cut can end in the middle of a line.
        match answer["stopReason"].as_str() {
            Some("end_turn") => {}
            Some("max_tokens") => {
                return Err(wrong(
                    "the reply was cut off at the most tokens the harness lets it hold, and \
                     nothing of it is taken"
                        .to_owned(),
                ));
            }
            Some("refusal") => {
                return Err(wrong(
                    "the harness's model refused to answer this turn".to_owned(),
                ));
            }
            Some(_) | None => {
                return Err(wrong(
                    "the reply did not end as a whole one does (its `stopReason` is not \
                     `end_turn`), and nothing of it is taken"
                        .to_owned(),
                ));
            }
        }
        let reply = reply.trim();
        if reply.is_empty() {
            return Err(ModelError::Transient(
                "the harness ended its turn and gave no reply".to_owned(),
            ));
        }
        self.session = Some((session, rules.to_owned()));
        Ok(reply.to_owned())
    }
}
