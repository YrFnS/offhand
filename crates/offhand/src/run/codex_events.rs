//! What Codex prints with `--json`, read line by line: which lines are the
//! model's answer, which close the turn, and which end the run because
//! Codex did, or says it did, something offhand takes no reply after.
//!
//! One thing is passed over that is a tool: a call of `exec` or `wait`,
//! the two tools the model of Codex 0.179.0 is always shown, in a stream
//! in which Codex has said before its turn that what runs them is off and
//! that they fail closed. Its model calls `exec` in about half its
//! replies, is answered an error, and then answers. The events of such a
//! call read the same whether it ran or not, so this rests on Codex's own
//! statement and not on a result offhand can see: `FAILS_CLOSED` holds
//! the words of 0.179.0, and where a later version words it otherwise, or
//! says nothing, a call of either ends the run as every other tool does.

use offhand_core::brain::ModelError;
use offhand_core::text::{shorten, visible};
use serde_json::Value;

/// The types of item Codex may say it has started, changed or finished:
/// the model's message, its reasoning, and a warning or error of Codex's
/// own. An item of any other type is a tool at work: 0.179.0 names
/// `command_execution`, `file_change`, `mcp_tool_call`, `tool_call`,
/// `collab_tool_call`, `web_search`, `todo_list`, `hook_prompt` and
/// `sub_agent_activity`, and a type a later version adds is none of these
/// three either.
const ITEMS: [&str; 3] = ["agent_message", "reasoning", "error"];

/// The words of the warning Codex 0.179.0 prints before a turn when the
/// feature `code_mode_host` is off: "Code Mode is unavailable because
/// code-mode host is disabled. Code mode will fail closed; ...". All of
/// them are in the one that counts.
const FAILS_CLOSED: [&str; 2] = ["code-mode host is disabled", "Code mode will fail closed"];

/// The tools that warning is about, by the names a `tool_call` item gives
/// them.
const CODE_MODE: [&str; 2] = ["exec", "wait"];

/// What one line Codex printed is to the reply.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Event {
    /// Nothing: the turn started, a warning, the model's reasoning, what
    /// it said before its answer, or a call that Codex said runs nothing.
    Other,
    /// A message of the model's answer, whole.
    Message(String),
    /// The turn is over, and so is the reply.
    Closed,
    /// No reply can be taken from what was printed, and why. The program
    /// is read no further.
    Wrong(String),
}

/// What the lines of one program have said so far that a later line is
/// read by.
#[derive(Debug, Default)]
pub(super) struct Events {
    /// The turn has started: what Codex says of itself came before.
    turn: bool,
    /// Codex said, before the turn, that `exec` and `wait` fail closed.
    fails_closed: bool,
}

impl Events {
    /// What `line`, the next of the lines Codex 0.179.0 prints with
    /// `--json`, is. Each is an event: `thread.started`, `turn.started`,
    /// `error` (Codex is trying again), `turn.completed`, `turn.failed`,
    /// and `item.started`, `item.updated` and `item.completed`, which hold
    /// an item and its type. A message of the model's comes whole in the
    /// event that completes it, and one it calls `commentary` is talk
    /// before its answer.
    ///
    /// Nothing is guessed: a line that is not such an event, an event this
    /// does not know and an item whose type is not one of `ITEMS` are each
    /// wrong, but for the calls the module says are passed over. So a tool
    /// that a later version of Codex has ends the run at the first line
    /// that says it is used.
    pub(super) fn event(&mut self, line: &[u8]) -> Event {
        let Ok(Value::Object(event)) = serde_json::from_slice::<Value>(line) else {
            let why = "the harness printed a line that is not an event of `codex exec --json`, \
                       and it was ended: offhand reads no reply from what it cannot read whole";
            return Event::Wrong(why.to_owned());
        };
        let named = |text: &str| shorten(&visible(text), 40);
        let kind = event.get("type").and_then(Value::as_str);
        match kind.unwrap_or_default() {
            "thread.started" | "error" => Event::Other,
            "turn.started" => {
                self.turn = true;
                Event::Other
            }
            "turn.completed" => Event::Closed,
            "turn.failed" => Event::Wrong(
                "the harness answered with an error, and what it printed was not taken for a \
                 reply. offhand reads none of what it says of its errors: run the harness by \
                 hand to see them"
                    .to_owned(),
            ),
            kind @ ("item.started" | "item.updated" | "item.completed") => {
                let item = event.get("item").unwrap_or(&Value::Null);
                let of = item["type"].as_str().unwrap_or_default();
                let tool = item["tool"].as_str().unwrap_or_default();
                if of == "tool_call" && self.fails_closed && CODE_MODE.contains(&tool) {
                    return Event::Other;
                }
                if !ITEMS.contains(&of) {
                    return Event::Wrong(format!(
                        "this version of Codex tried to use a tool, which offhand does not \
                         allow: it started an item of the type `{}`, and was ended. offhand \
                         takes a message, the model's reasoning and nothing else from it",
                        named(of)
                    ));
                }
                let whole = kind == "item.completed";
                let said =
                    |words: &&str| item["message"].as_str().is_some_and(|m| m.contains(*words));
                if of == "error" && whole && !self.turn && item["severity"] == "warning" {
                    self.fails_closed |= FAILS_CLOSED.iter().all(said);
                }
                match item["text"].as_str() {
                    Some(text)
                        if of == "agent_message" && whole && item["phase"] != "commentary" =>
                    {
                        Event::Message(text.to_owned())
                    }
                    _ => Event::Other,
                }
            }
            other => Event::Wrong(format!(
                "the harness printed an event offhand does not know from Codex, `{}`, and was \
                 ended: a version of Codex that says something new may do something new",
                named(other)
            )),
        }
    }
}

/// The reply in what Codex printed: the messages of the model's answer up
/// to the line that closes the turn, each on lines of its own, without the
/// blank at either end. None when the turn was never closed.
pub(super) fn reply_of(printed: &str) -> Result<String, ModelError> {
    let mut read = Events::default();
    let mut reply = Vec::new();
    let mut closed = false;
    for line in printed.lines() {
        match read.event(line.as_bytes()) {
            Event::Other => {}
            Event::Message(text) => reply.push(text),
            Event::Wrong(why) => return Err(ModelError::Final(why)),
            Event::Closed => {
                closed = true;
                break;
            }
        }
    }
    let reply = reply.join("\n");
    let reply = reply.trim();
    if !closed || reply.is_empty() {
        return Err(ModelError::Transient(
            "the harness ended well and printed no reply".to_owned(),
        ));
    }
    Ok(reply.to_owned())
}
