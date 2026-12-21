//! Claude Code as the harness of `offhand run`: what its program, `claude`,
//! is started with. The options are those of its version 2.1.353.

use std::path::Path;
use std::process::Command;
use std::time::Duration;

use offhand_core::brain::ModelError;

use super::harness::ask;

/// What tells Claude Code that it has no MCP server.
const NO_SERVERS: &str = r#"{"mcpServers":{}}"#;

/// Claude Code, asked for one reply to what its standard input holds, with
/// `rules` as its whole system prompt: it prints the reply as text and
/// keeps no session, and it has none of its tools, no MCP server and no
/// settings file of the person's or of a project, so no hook of theirs
/// runs either.
pub(super) fn command(program: &Path, model: &str, rules: &str) -> Command {
    command_as(program, &["--output-format", "text"], model, rules)
}

/// Claude Code's one reply to `said`: all that a program `command` starts
/// has printed when it ends (see `Started::ask`).
pub(super) fn reply(
    program: &Path,
    model: &str,
    rules: &str,
    said: &str,
    wait: Duration,
    stopped: &mut dyn FnMut() -> bool,
) -> Result<String, ModelError> {
    ask(command(program, model, rules), said, wait, stopped)
}

/// `claude`, reading and printing as the options `format` say.
pub(super) fn command_as(program: &Path, format: &[&str], model: &str, rules: &str) -> Command {
    let mut command = Command::new(program);
    command.arg("-p").args(format);
    command.args(["--no-session-persistence", "--tools", ""]);
    command.args(["--strict-mcp-config", "--mcp-config", NO_SERVERS]);
    command.args(["--setting-sources", ""]);
    if !model.is_empty() {
        command.args(["--model", model]);
    }
    command.args(["--system-prompt", rules]);
    command
}
