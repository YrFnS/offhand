//! OpenAI's Codex CLI as the harness of `offhand run`: what its program,
//! `codex`, is started with. The options are those of its version 0.179.0,
//! read from `codex exec --help`, `codex features list` and the settings
//! it names in its own errors, and each was tried against that version.
//!
//! Codex has no option that takes its tools away as a list, so they go one
//! by one, and what is left is held twice. The model it asks is still
//! shown two tools, `exec` and `wait`, which run JavaScript that calls the
//! others: with the feature `code_mode_host` off Codex answers a call of
//! either with an error and runs nothing. Called past those two, a patch
//! is refused by the read-only sandbox, the three tools that list and read
//! the resources of MCP servers find no server, and every other tool is
//! refused as unsupported.
//!
//! Two texts of the person's still reach the model, since no option leaves
//! them out: the `AGENTS.md` of the Codex folder in their home, with every
//! turn, and the `SKILL.md` of a skill they installed when a turn holds
//! `$` and that skill's name. Neither can give the model a tool.
//!
//! Codex reads its whole turn before it does anything else, so a program
//! started ahead of its turn answers no sooner, and `harness.standby` is
//! not used for it.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs};

use serde_json::Value;

/// The folder Codex is started in: one of offhand's own in the temporary
/// folder, which holds nothing. Of a folder in a Git repository Codex
/// sends its service the path, the addresses the repository is fetched
/// from and its last commit, with every turn; of a folder in none it
/// sends nothing.
fn folder() -> PathBuf {
    env::temp_dir().join("offhand-codex")
}

/// How it runs: for one turn and without a question (`exec`), with no
/// `config.toml` of the person's, so none of their MCP servers, plugins
/// or trusted projects, and so no settings of a project either; none of
/// their rules that let a command run unasked; no session kept; in a
/// folder that need not be a Git repository; a setting it does not know
/// ends it, so a later version does not pass over one of these unsaid;
/// no agent of its own to start; a sandbox that lets nothing be written;
/// and no colour codes in the reply.
const RUN: [&str; 11] = [
    "exec",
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
/// of the person's skills; no tool that asks the person; nothing said of
/// the folder, the shell, the day or the sandbox; and no line in its
/// history file.
const SET: [&str; 8] = [
    r#"approval_policy="never""#,
    r#"web_search="disabled""#,
    "project_doc_max_bytes=0",
    "skills.include_instructions=false",
    "tools.experimental_request_user_input.enabled=false",
    "include_environment_context=false",
    "include_permissions_instructions=false",
    r#"history.persistence="none""#,
];

/// Codex, asked for one reply to what its standard input holds, with
/// `rules` in the place of its own instructions: it prints the reply as
/// text and keeps no session, and what it has of tools does nothing (see
/// the module). It is started in `folder`, which is made when it is
/// missing: where it cannot be made, the program does not start.
pub(super) fn command(program: &Path, model: &str, rules: &str) -> Command {
    let mut command = Command::new(program);
    let folder = folder();
    _ = fs::create_dir_all(&folder);
    command.current_dir(folder);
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
