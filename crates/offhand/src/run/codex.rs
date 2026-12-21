//! OpenAI's Codex CLI as the harness of `offhand run`: what its program,
//! `codex`, is started with, where, and how what it prints is read. The
//! options are those of its version 0.179.0, read from `codex exec
//! --help`, `codex features list` and the settings it names in its own
//! errors, and each was tried against that version.
//!
//! Codex has no option that takes its tools away as a list, so they go one
//! by one, which holds for the version the list was written for and no
//! other: Codex updates itself, and a tool a later version adds is on. So
//! what it prints is read as it prints it (`--json`, one event a line), and
//! the first event of an item that is not the model's message, its
//! reasoning or a warning ends the program and the run (see `event`). That
//! is seen once Codex says so: a tool of a later version may have started,
//! or have run, by then, and no reply is taken from that program.
//!
//! As of 0.179.0 the model is still shown two tools, `exec` and `wait`,
//! which run JavaScript that calls the others (`apply_patch`, three that
//! list and read the resources of MCP servers, and `clock__curr_time`):
//! with the feature `code_mode_host` off Codex answers a call of either
//! with an error and runs nothing, and a model that calls one ends the run
//! as above, which the model of 0.179.0 does in about half its replies.
//! The events do not say whether a call of `exec` ran: with the feature on
//! they read the same, but for a warning before the turn that is then not
//! printed. Seen with a stand-in for the model service and not with the
//! real model, which called no tool it was not shown: called past those
//! two, a patch is refused by the read-only sandbox, the three tools for
//! MCP resources find no server, and every other tool is refused as
//! unsupported.
//!
//! Two texts of the person's still reach the model, since no option leaves
//! them out: the `AGENTS.md` of their Codex folder, with every turn, and
//! the `SKILL.md` of a skill of their own (in the `skills` folder of their
//! Codex folder, or in `.agents/skills` of their home) when a turn holds
//! `$` and that skill's name. The skills Codex brings itself are left out
//! by a setting. Neither text can give the model a tool.
//!
//! Codex reads its whole turn before it does anything else, so a program
//! started ahead of its turn answers no sooner, and `harness.standby` is
//! not used for it.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use std::{env, fs, process};

use offhand_core::brain::ModelError;
use offhand_core::text::{shorten, visible};
use serde_json::Value;

use super::harness::Started;

/// How it runs: for one turn and without a question (`exec`), printing
/// each thing it does as a line of JSON; with no `config.toml` of the
/// person's, so none of their MCP servers, plugins or trusted projects,
/// and so no settings of a project either; none of their rules that let a
/// command run unasked; no session kept; in a folder that need not be a
/// Git repository; a setting it does not know ends it, so a later version
/// does not pass over one of these unsaid; no agent of its own to start;
/// a sandbox that lets nothing be written; and no colour codes.
const RUN: [&str; 12] = [
    "exec",
    "--json",
    "--ignore-user-config",
    "--ignore-rules",
    "--ephemeral",
    "--skip-git-repo-check",
    "--strict-config",
    "--no-subagents",
    "--sandbox",
    "read-only",
    "--color",
    "never",
];

/// The features turned off: its tools that run a command or JavaScript,
/// read a picture, wait or start an agent; the apps, plugins and hooks of
/// the person's; and its tools for goals, pictures, the screen and the
/// browser, with what suggests a tool or installs an MCP server for a
/// skill.
const OFF: [&str; 15] = [
    "shell_tool",
    "unified_exec",
    "code_mode_host",
    "view_image",
    "sleep_tool",
    "multi_agent",
    "apps",
    "plugins",
    "hooks",
    "goals",
    "image_generation",
    "computer_use",
    "browser_use",
    "tool_suggest",
    "skill_mcp_dependency_install",
];

/// The settings: it asks nobody whether a command may run, and none may;
/// no search of the web; no `AGENTS.md` of the folder it runs in; no list
/// of the person's skills, and none of the skills Codex brings itself; the
/// folder it runs in is the whole project, so it looks in no folder above
/// for a project's skills; no tool that asks the person; nothing said of
/// the folder, the shell, the day or the sandbox; and no line in its
/// history file.
const SET: [&str; 10] = [
    r#"approval_policy="never""#,
    r#"web_search="disabled""#,
    "project_doc_max_bytes=0",
    "skills.include_instructions=false",
    "skills.bundled.enabled=false",
    "project_root_markers=[]",
    "tools.experimental_request_user_input.enabled=false",
    "include_environment_context=false",
    "include_permissions_instructions=false",
    r#"history.persistence="none""#,
];

/// The types of item Codex may say it has started, changed or finished:
/// the model's message, its reasoning, and a warning or error of Codex's
/// own. An item of any other type is a tool at work: 0.179.0 names
/// `command_execution`, `file_change`, `mcp_tool_call`, `tool_call`,
/// `collab_tool_call`, `web_search`, `todo_list`, `hook_prompt` and
/// `sub_agent_activity`, and a type a later version adds is none of these
/// three either.
const ITEMS: [&str; 3] = ["agent_message", "reasoning", "error"];

/// Codex, asked for one reply to what its standard input holds, with
/// `rules` in the place of its own instructions, started in `folder`: it
/// prints what it does as lines of JSON and keeps no session, and what it
/// has of tools does nothing (see the module). Git, which Codex asks what
/// repository the folder is in, is told to look no higher than the folder:
/// of a repository Codex sends its service the path, the addresses it is
/// fetched from and its last commit, with every turn.
pub(super) fn command(program: &Path, model: &str, rules: &str, folder: &Path) -> Command {
    let mut command = Command::new(program);
    command.current_dir(folder);
    if let Some(above) = folder.parent() {
        command.env("GIT_CEILING_DIRECTORIES", above);
    }
    command.args(RUN);
    for feature in OFF {
        command.args(["--disable", feature]);
    }
    for setting in SET {
        command.args(["-c", setting]);
    }
    if !model.is_empty() {
        command.args(["--model", model]);
    }
    command.args(["-c", &format!("instructions={}", quoted(rules))]);
    command
}

/// `text` as a string of TOML, which is how Codex reads the value of a
/// setting. A string of JSON is one, but for the character U+007F, which
/// TOML takes only escaped.
pub(super) fn quoted(text: &str) -> String {
    Value::from(text).to_string().replace('\u{7f}', "\\u007F")
}

/// A folder that offhand made for one program of Codex to start in, and
/// that is removed with all it holds when this is let go. Codex reads the
/// skills and settings of the folder it is started in, so the folder is
/// one that no other program had the time to put any in.
#[derive(Debug)]
pub(super) struct Folder(PathBuf);

impl Folder {
    /// Makes the folder `at`, which only its maker can read or write to.
    /// One that is there already is another program's and is not used.
    pub(super) fn new(at: &Path) -> Result<Self, ModelError> {
        let mut maker = fs::DirBuilder::new();
        // Not the folders above it, and not one that is there.
        maker.recursive(false);
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut maker, 0o700);
        let made = maker.create(at);
        made.map(|()| Self(at.to_owned())).map_err(|error| {
            ModelError::Final(format!(
                "the harness was not started: offhand could not make `{}`, the empty folder it \
                 starts Codex in: {error}",
                at.display()
            ))
        })
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        _ = fs::remove_dir_all(&self.0);
    }
}

/// Where the folder for the next program goes: a name in the temporary
/// folder that no earlier program of this or another offhand was given.
fn fresh() -> PathBuf {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    let now = now.map_or(0, |now| now.as_nanos());
    env::temp_dir().join(format!("offhand-codex-{}-{now}", process::id()))
}

/// Codex's one reply to `said` (see `reply_in`), from a program started in
/// a folder made for it.
pub(super) fn reply(
    program: &Path,
    model: &str,
    rules: &str,
    said: &str,
    wait: Duration,
    stopped: &mut dyn FnMut() -> bool,
) -> Result<String, ModelError> {
    let start = |folder: &Path| command(program, model, rules, folder);
    reply_in(&fresh(), start, said, wait, stopped)
}

/// The reply to `said` of the program `start` makes for the folder `at`,
/// which is made before the program starts and removed once it has ended.
/// The program is read as `Started::ask` reads one, with its bounds on the
/// time and on all it prints, up to the line that ends its turn.
pub(super) fn reply_in(
    at: &Path,
    start: impl FnOnce(&Path) -> Command,
    said: &str,
    wait: Duration,
    stopped: &mut dyn FnMut() -> bool,
) -> Result<String, ModelError> {
    // Let go last, when the program it held has ended.
    let folder = Folder::new(at)?;
    let ends = |line: &[u8]| !matches!(event(line), Event::Message(_) | Event::Other);
    let printed = Started::new(start(&folder.0))?.ask(said, ends, wait, stopped)?;
    reply_of(&printed)
}

/// What one line Codex printed is to the reply.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Event {
    /// Nothing: the turn started, a warning, the model's reasoning, or
    /// what it said before its answer.
    Other,
    /// A message of the model's answer, whole.
    Message(String),
    /// The turn is over, and so is the reply.
    Closed,
    /// No reply can be taken from what was printed, and why. The program
    /// is read no further.
    Wrong(String),
}

/// What `line` of the lines Codex 0.179.0 prints with `--json` is. Each is
/// an event: `thread.started`, `turn.started`, `error` (Codex is trying
/// again), `turn.completed`, `turn.failed`, and `item.started`,
/// `item.updated` and `item.completed`, which hold an item and its type.
/// A message of the model's comes whole in the event that completes it,
/// and one it calls `commentary` is talk before its answer.
///
/// Nothing is guessed: a line that is not such an event, an event this
/// does not know and an item whose type is not one of `ITEMS` are each
/// wrong, so a tool that a later version of Codex has ends the run at the
/// first line that says it is used.
pub(super) fn event(line: &[u8]) -> Event {
    let Ok(Value::Object(event)) = serde_json::from_slice::<Value>(line) else {
        let why = "the harness printed a line that is not an event of `codex exec --json`, and \
                   it was ended: offhand reads no reply from what it cannot read whole";
        return Event::Wrong(why.to_owned());
    };
    let named = |text: &str| shorten(&visible(text), 40);
    let kind = event
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or_default();
    match kind {
        "thread.started" | "turn.started" | "error" => Event::Other,
        "turn.completed" => Event::Closed,
        "turn.failed" => Event::Wrong(
            "the harness answered with an error, and what it printed was not taken for a reply. \
             offhand reads none of what it says of its errors: run the harness by hand to see \
             them"
                .to_owned(),
        ),
        "item.started" | "item.updated" | "item.completed" => {
            let item = event.get("item").unwrap_or(&Value::Null);
            let of = item["type"].as_str().unwrap_or_default();
            if !ITEMS.contains(&of) {
                return Event::Wrong(format!(
                    "this version of Codex tried to use a tool, which offhand does not allow: \
                     it started an item of the type `{}`, and was ended. offhand takes a \
                     message, the model's reasoning and nothing else from it",
                    named(of)
                ));
            }
            let answer = of == "agent_message" && kind == "item.completed";
            match item["text"].as_str() {
                Some(text) if answer && item["phase"] != "commentary" => {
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

/// The reply in what Codex printed: the messages of the model's answer up
/// to the line that closes the turn, each on lines of its own, without the
/// blank at either end. None when the turn was never closed.
pub(super) fn reply_of(printed: &str) -> Result<String, ModelError> {
    let mut reply = Vec::new();
    let mut closed = false;
    for line in printed.lines() {
        match event(line.as_bytes()) {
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
