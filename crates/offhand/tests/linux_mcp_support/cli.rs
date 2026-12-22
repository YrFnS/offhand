//! The built binary run as `offhand <args>`, for the display tests of the
//! command line (`linux_rows*`): its exit code, what it printed and, with
//! `--json`, the one envelope.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use serde_json::Value;

/// What one run printed and ended with.
pub struct Run {
    pub code: i32,
    pub out: String,
    pub err: String,
}

impl Run {
    /// The envelope of a `--json` run.
    pub fn json(&self) -> Value {
        serde_json::from_str(&self.out)
            .unwrap_or_else(|e| panic!("one JSON object: {e}: {}", self.out))
    }

    /// The error code of a failed `--json` run, or of the batch it stopped.
    pub fn code(&self) -> String {
        let json = self.json();
        let at = |v: &Value| v.as_str().map(str::to_owned);
        at(&json["error"]["code"])
            .or_else(|| at(&json["data"]["stopped"]["code"]))
            .unwrap_or_else(|| panic!("no error code in {}", self.out))
    }
}

/// Runs the binary with `args`, the settings file `config`, the extra
/// environment `env` and `stdin` on its standard input (none: closed).
pub fn run(args: &[&str], config: &Path, env: &[(&str, &str)], stdin: Option<&str>) -> Run {
    exec(args, Some(config), env, stdin)
}

/// `run`, and with `config` none the binary finds its settings file itself.
pub fn exec(
    args: &[&str],
    config: Option<&Path>,
    env: &[(&str, &str)],
    stdin: Option<&str>,
) -> Run {
    let mut command = Command::new(env!("CARGO_BIN_EXE_offhand"));
    command.args(args);
    if let Some(config) = config {
        command.arg("--config").arg(config);
    }
    command
        .env_remove("WAYLAND_DISPLAY")
        // The list of agents is in the home folder: not in the person's.
        .env("HOME", env!("CARGO_TARGET_TMPDIR"))
        .envs(env.iter().copied());
    command.stdin(if stdin.is_some() {
        Stdio::piped()
    } else {
        Stdio::null()
    });
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = command.spawn().expect("the offhand binary starts");
    if let (Some(text), Some(mut pipe)) = (stdin, child.stdin.take()) {
        pipe.write_all(text.as_bytes())
            .expect("offhand reads its stdin");
    }
    let output = child.wait_with_output().expect("offhand ends");
    Run {
        code: output.status.code().unwrap_or(-1),
        out: String::from_utf8_lossy(&output.stdout).into_owned(),
        err: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

/// A window as `observe --json` reads it.
pub struct Read {
    pub handle: String,
    pub mark: String,
    pub elements: Vec<Value>,
}

impl Read {
    /// The id of the element of `role` called `name`.
    pub fn id(&self, role: &str, name: &str) -> u64 {
        let found = self
            .elements
            .iter()
            .find(|e| e["role"] == role && e["name"] == name);
        found
            .and_then(|e| e["id"].as_u64())
            .unwrap_or_else(|| panic!("no {role} {name:?}"))
    }
}

/// The window titled `title`, read now with the settings file `config`.
pub fn observe(title: &str, config: &Path, env: &[(&str, &str)]) -> Option<Read> {
    let read = run(&["observe", "--title", title, "--json"], config, env, None);
    let json: Value = serde_json::from_str(&read.out).ok()?;
    let data = &json["data"];
    Some(Read {
        handle: data["window"]["handle"].to_string(),
        mark: data["mark"].as_str()?.to_owned(),
        elements: data["snapshot"]["elements"].as_array()?.clone(),
    })
}

/// Writes the settings file `name` with `text` into `dir`.
pub fn config(dir: &Path, name: &str, text: &str) -> std::path::PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, text).expect("a settings file is written");
    path
}

/// `act --json` on the window titled `title` as it reads just now: the mark
/// of that read, `mode` (none: the default), then `lines`.
pub fn act(
    title: &str,
    config: &Path,
    env: &[(&str, &str)],
    mode: Option<&str>,
    lines: &[&str],
) -> Run {
    let read = observe(title, config, env).unwrap_or_else(|| panic!("offhand reads {title:?}"));
    let mut args = vec![
        "act",
        "--window",
        &read.handle,
        "--snapshot",
        &read.mark,
        "--json",
    ];
    args.extend(mode.map(|mode| ["--mode", mode]).into_iter().flatten());
    args.extend_from_slice(lines);
    run(&args, config, env, None)
}
