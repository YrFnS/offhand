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
//! reasoning or a warning ends the program and the run (`codex_events`).
//! That is seen once Codex says so: a tool of a later version may have
//! started, or have run, by then, and no reply is taken from that program.
//!
//! As of 0.179.0 the model is still shown two tools, `exec` and `wait`,
//! which run JavaScript that calls the others (`apply_patch`, three that
//! list and read the resources of MCP servers, and `clock__curr_time`):
//! with the feature `code_mode_host` off Codex answers a call of either
//! with an error and runs nothing, and says so before the turn. Its model
//! calls `exec` all the same, in about half its replies, and such a call
//! is the one tool that does not end the run, for as long as Codex makes
//! that statement (`codex_events` says what that rests on). Seen with a
//! stand-in for the model service and not with the real model, which
//! called no tool it was not shown: called past those two, a patch is
//! refused by the read-only sandbox, the three tools for MCP resources
//! find no server, and every other tool is refused as unsupported.
//!
//! Two texts of the person's still reach the model, since no option leaves
//! them out: the `AGENTS.md` of their Codex folder, with every turn, and
//! the `SKILL.md` of some skills of their own (in the `skills` folder of
//! their Codex folder, or in `.agents/skills` of their home; which of them
//! was not determined) when a turn holds `$` and that skill's name. The
//! skills Codex brings itself are left out by a setting. Neither text can
//! give the model a tool.
//!
//! Codex reads its whole turn before it does anything else, so a program
//! started ahead of its turn answers no sooner, and `harness.standby` is
//! not used for it.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use std::{env, fs, process};

use offhand_core::brain::ModelError;
use serde_json::Value;

use super::codex_events::{Event, Events, reply_of};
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

/// What the rules end with for Codex, whose model is shown two tools it
/// cannot use. It is there for speed and nothing rests on it: a call that
/// is refused costs a reply one to four seconds. With these words the
/// model of 0.179.0 called `exec` in one of ten replies to one turn, and
/// without them in two of six; over seven runs of three tasks it still
/// called one in 9 of 21 replies.
const NO_TOOLS: &str = "You have no tools here. The tools named `exec` and `wait` answer every \
                        call with an error and run nothing: never call them. Your whole answer \
                        is the text of your reply.";

/// Codex, asked for one reply to what its standard input holds, with
/// `rules` and `NO_TOOLS` in the place of its own instructions, started in
/// `folder`: it prints what it does as lines of JSON and keeps no session,
/// and what it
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
    let rules = format!("{rules}\n\n{NO_TOOLS}");
    command.args(["-c", &format!("instructions={}", quoted(&rules))]);
    command
}

/// `text` as a string of TOML, which is how Codex reads the value of a
/// setting. A string of JSON is one, but for the character U+007F, which
/// TOML takes only escaped.
pub(super) fn quoted(text: &str) -> String {
    Value::from(text).to_string().replace('\u{7f}', "\\u007F")
}

/// A folder that offhand made for one program of a harness to start in, and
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
                 starts the harness in: {error}",
                at.display()
            ))
        })
    }
}

impl Folder {
    pub(super) fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        _ = fs::remove_dir_all(&self.0);
    }
}

/// Where the folder for the next program goes: a name in the temporary
/// folder that no earlier program of this or another offhand was given.
pub(super) fn fresh(harness: &str) -> PathBuf {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    let now = now.map_or(0, |now| now.as_nanos());
    env::temp_dir().join(format!("offhand-{harness}-{}-{now}", process::id()))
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
    reply_in(&fresh("codex"), start, said, wait, stopped)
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
    let mut read = Events::default();
    let ends = move |line: &[u8]| !matches!(read.event(line), Event::Message(_) | Event::Other);
    let printed = Started::new(start(&folder.0))?.ask(said, ends, wait, stopped)?;
    reply_of(&printed)
}
