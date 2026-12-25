//! `offhand mcp --print-config`: the entry that starts this server, in each
//! harness's own config format, ready to paste. It starts no server and
//! reads no screen.
//!
//! The formats belong to other tools and change with them. Each was read
//! from the harness's own documentation on 2026-12-18; `HARNESSES` names
//! the page.

use std::path::{self, Path, PathBuf};
use std::{env, iter};

#[cfg(test)]
use offhand_core::desktop::Desktop;
use offhand_core::desktop::Desktops;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::modes::Mode;
use serde_json::{Value, json};

use crate::args::McpArgs;

/// The name the harness knows the server by.
pub const NAME: &str = "offhand";

pub struct Harness {
    pub name: &'static str,
    /// The files the entry may go in, as the harness documents them.
    files: &'static str,
    /// The one of these files that is the person's own, for every project.
    pub own: Own,
    /// The names, from the outermost in, of the objects in that file which the
    /// entry goes in. None for a file of TOML, whose end takes it.
    pub within: Option<&'static [&'static str]>,
    /// The whole file with the entry that runs the executable with these
    /// arguments.
    pub entry: fn(&str, &[String]) -> String,
}

/// Where a harness keeps the settings a person has for every project.
pub struct Own {
    /// The variable that names the folder, where the harness has one.
    pub variable: Option<&'static str>,
    /// The folder, from the person's home, when no variable names it.
    pub folder: &'static str,
    pub file: &'static str,
}

/// Every harness, in the order printed. A new one is one entry here.
pub const HARNESSES: [Harness; 4] = [
    // https://code.claude.com/docs/en/mcp
    Harness {
        name: "Claude Code",
        files: ".mcp.json in a project, or ~/.claude.json for every project",
        own: Own {
            variable: Some("CLAUDE_CONFIG_DIR"),
            folder: "",
            file: ".claude.json",
        },
        within: Some(&["mcpServers"]),
        entry: mcp_servers,
    },
    // https://learn.chatgpt.com/docs/extend/mcp?surface=cli
    Harness {
        name: "Codex",
        files: "~/.codex/config.toml, or .codex/config.toml in a trusted project",
        own: Own {
            variable: Some("CODEX_HOME"),
            folder: ".codex",
            file: "config.toml",
        },
        within: None,
        entry: codex,
    },
    // https://docs.grok.com/build/agents-window/mcp, where
    // https://cursor.com/docs/context/mcp now leads
    Harness {
        name: "Cursor",
        files: ".cursor/mcp.json in a project, or ~/.cursor/mcp.json for every project",
        own: Own {
            variable: None,
            folder: ".cursor",
            file: "mcp.json",
        },
        within: Some(&["mcpServers"]),
        entry: mcp_servers,
    },
    // https://opencode.ai/docs/mcp-servers/ and https://opencode.ai/config.json
    Harness {
        name: "OpenCode",
        files: "opencode.json in a project, or ~/.config/opencode/opencode.json for every project",
        own: Own {
            variable: Some("XDG_CONFIG_HOME"),
            folder: ".config",
            file: "opencode/opencode.json",
        },
        within: Some(&["mcp", "servers"]),
        entry: opencode,
    },
];

/// Prints the entries for the executable that is running, with the mode,
/// the desktop, `--no-watch`, the config file and `--read-only` as this
/// call named them. The config file need not exist.
pub fn run(args: &McpArgs, desktop: Option<Desktops>, no_watch: bool) -> Result<(), Error> {
    let (exe, config) = started(args.config.as_deref())?;
    let run = (args.mode, desktop);
    let shown = render_all(&exe, args.read_only, run, no_watch, config.as_deref());
    crate::envelope::print(shown)
}

/// The executable that is running and the config file as an entry names
/// them, by their whole paths.
pub fn started(config: Option<&Path>) -> Result<(String, Option<String>), Error> {
    let exe = env::current_exe().map_err(|error| io(format!("finding offhand: {error}")))?;
    let config = match config {
        Some(path) => {
            let path =
                path::absolute(path).map_err(|error| io(format!("{}: {error}", path.display())))?;
            Some(unicode(path)?)
        }
        None => None,
    };
    Ok((unicode(exe)?, config))
}

/// `render_on` for a call that named no desktop: what this module's tests
/// render.
#[cfg(test)]
pub fn render(exe: &str, read_only: bool, mode: Option<Mode>, config: Option<&str>) -> String {
    render_on(exe, read_only, (mode, None), config)
}

/// `render_all` for a call without `--no-watch`: what the tests of a
/// desktop render.
#[cfg(test)]
pub fn render_on(
    exe: &str,
    read_only: bool,
    (mode, desktop): (Option<Mode>, Option<Desktop>),
    config: Option<&str>,
) -> String {
    let run = (mode, desktop.map(Desktops::from));
    render_all(exe, read_only, run, false, config)
}

/// The whole output: for each harness a line naming it and its files, then
/// its entry, with an empty line between any two parts. `run` is the mode
/// and the desktop the call named, and `no_watch` whether it had
/// `--no-watch`.
pub fn render_all(
    exe: &str,
    read_only: bool,
    (mode, desktop): (Option<Mode>, Option<Desktops>),
    no_watch: bool,
    config: Option<&str>,
) -> String {
    let args = arguments(read_only, (mode, desktop), no_watch, config);
    let parts: Vec<String> = HARNESSES
        .iter()
        .map(|harness| {
            let entry = (harness.entry)(exe, &args);
            format!("{}: {}\n\n{entry}\n", harness.name, harness.files)
        })
        .collect();
    parts.join("\n")
}

/// The arguments that start the server, as `render_all` was told them.
pub fn arguments(
    read_only: bool,
    (mode, desktop): (Option<Mode>, Option<Desktops>),
    no_watch: bool,
    config: Option<&str>,
) -> Vec<String> {
    let mut args = vec!["mcp".to_owned()];
    if read_only {
        args.push("--read-only".to_owned());
    }
    if let Some(mode) = mode {
        args.extend(["--mode".to_owned(), mode.as_str().to_owned()]);
    }
    if let Some(desktop) = desktop {
        args.extend(["--desktop".to_owned(), desktop.as_str().to_owned()]);
    }
    if no_watch {
        args.push("--no-watch".to_owned());
    }
    if let Some(config) = config {
        args.extend(["--config".to_owned(), config.to_owned()]);
    }
    args
}

/// Claude Code and Cursor: the command and its arguments apart.
fn mcp_servers(exe: &str, args: &[String]) -> String {
    let server = json!({ "type": "stdio", "command": exe, "args": args });
    format!("{:#}", json!({ "mcpServers": { NAME: server } }))
}

/// OpenCode: the command and its arguments as one list.
fn opencode(exe: &str, args: &[String]) -> String {
    let command: Vec<&str> = iter::once(exe)
        .chain(args.iter().map(String::as_str))
        .collect();
    let server = json!({ "type": "local", "command": command });
    let file = json!({
        "$schema": "https://opencode.ai/config.json",
        "mcp": { "servers": { NAME: server } },
    });
    format!("{file:#}")
}

fn codex(exe: &str, args: &[String]) -> String {
    let args: Vec<String> = args.iter().map(|arg| toml_string(arg)).collect();
    format!(
        "[mcp_servers.{NAME}]\ncommand = {}\nargs = [{}]",
        toml_string(exe),
        args.join(", ")
    )
}

/// A TOML basic string. Every escape JSON writes is one TOML reads; DEL is
/// the one character TOML wants escaped that JSON leaves as it is.
pub fn toml_string(text: &str) -> String {
    Value::from(text).to_string().replace('\u{7f}', "\\u007F")
}

/// JSON and TOML hold Unicode only, and a path changed to fit would start
/// nothing.
fn unicode(path: PathBuf) -> Result<String, Error> {
    path.into_os_string()
        .into_string()
        .map_err(|path| io(format!("{} is not Unicode", path.display())))
}

fn io(message: String) -> Error {
    Error::new(ErrorCode::Io, message)
}
