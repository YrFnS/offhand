//! The `[harness]` settings: what `offhand run` asks for its replies, the
//! person's own CLI harness or an HTTP endpoint they name.
//!
//! None is the default. The window's text goes to the harness or the
//! endpoint the person names here and to no other, and with none named
//! `offhand run` asks nobody. No endpoint and no model is a default: the
//! address of Anthropic's API is taken only when the person names that
//! service. The
//! key of an endpoint is never a value of this file, which agents read and
//! errors print: the file names the environment variable that holds it, or
//! for a service of `vendor` a private file.

use std::path::PathBuf;

use serde::Deserialize;

use crate::error::{Error, ErrorCode};

/// The most characters `model` may hold: longer than any model's name, and
/// short enough for an error to print whole.
const MODEL_CHARS_MOST: usize = 200;

/// The most characters `base_url` may hold.
const URL_CHARS_MOST: usize = 500;

/// The most characters `key_env` may hold.
const KEY_ENV_CHARS_MOST: usize = 100;

/// The most words `efforts` may hold. Each that a model refuses is one more
/// request on the first turn of a run.
const EFFORTS_MOST: usize = 5;

/// The most characters one of them may hold.
const EFFORT_CHARS_MOST: usize = 20;

/// The most `reply_tokens` may be: more than any model writes at once.
const REPLY_TOKENS_MOST: u32 = 1_000_000;

/// What the name in `key_env` begins with. The agent that offhand serves
/// can edit the config file, and the value of the variable goes to the
/// host the file names: with this, the file can name a variable the person
/// made for offhand, and none that holds the key of another program.
const KEY_ENV_START: &str = "OFFHAND_";

/// The hosts that are this computer itself, the only ones `base_url` may
/// name with `http`: a model server that runs here.
const LOOPBACK: [&str; 3] = ["127.0.0.1", "[::1]", "localhost"];

/// What `offhand run` can ask for its replies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum HarnessName {
    /// Nothing: `offhand run` has only the script its command line names.
    #[default]
    None,
    /// Claude Code, whose program is `claude`.
    Claude,
    /// OpenAI's Codex CLI, whose program is `codex`.
    Codex,
    /// OpenCode, whose program is `opencode`, asked over the Agent Client
    /// Protocol.
    Opencode,
    /// No program: the chat-completions route of the HTTP endpoint
    /// `base_url` names, which many model services and local model servers
    /// answer as OpenAI's API does.
    OpenaiCompatible,
    /// No program: Anthropic's own API, asked with the person's own key, or
    /// the endpoint `base_url` names when it answers as that API does.
    Anthropic,
    /// No program: a service of `VENDORS`, which `model` names with its
    /// model as `vendor:model`.
    Vendor,
}

impl HarnessName {
    /// The name as the config file writes it.
    pub const fn word(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Claude => "claude",
            Self::Codex => "codex",
            Self::Opencode => "opencode",
            Self::OpenaiCompatible => "openai-compatible",
            Self::Anthropic => "anthropic",
            Self::Vendor => "vendor",
        }
    }
}

/// What `offhand run` asks when its command line names no script, and how.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Harness {
    /// What is asked: `none`, `claude`, `codex`, `opencode`,
    /// `openai-compatible`, `anthropic` or `vendor`.
    pub name: HarnessName,
    /// The model that is asked for, as the harness or the endpoint names
    /// it. Empty: the harness's own choice; an endpoint has none, so
    /// `openai-compatible` and `anthropic` need a name. It holds no space, does not start
    /// with `-`, and is at most `MODEL_CHARS_MOST` characters. For `vendor`
    /// it is the service and its model, as in `openai:<model>`, and OpenCode
    /// names them as `openai/<model>`.
    pub model: String,
    /// Where an endpoint is sent each turn: `/chat/completions` is put after
    /// it, or `/messages` for `anthropic`, as in `https://api.example.com/v1`. `https`, or `http`
    /// to this computer itself (`127.0.0.1`, `[::1]`, `localhost`); a host,
    /// and maybe a port and a path; no user, password, query or fragment.
    /// At most `URL_CHARS_MOST` characters. Empty: none, and
    /// `openai-compatible` needs one; `anthropic` is then Anthropic's own.
    pub base_url: String,
    /// The name of the environment variable that holds the key of that
    /// endpoint, which goes to it and nowhere else. Empty: no key is sent,
    /// as a model server on this computer needs none. `KEY_ENV_START`, then
    /// letters, digits and `_`, at most `KEY_ENV_CHARS_MOST` characters.
    pub key_env: String,
    /// For `vendor`, in place of `key_env`: a file that holds a key for each
    /// service, as lines `openai = <key>`. A relative path is taken from the
    /// folder of the config file. No key is taken from a file that others can
    /// open. Empty: none.
    pub key_file: PathBuf,
    /// Take the key of the endpoint from the key store of the system, where
    /// `offhand key set` put it: Credential Manager on Windows, the Secret
    /// Service on Linux. It is stored for the host it goes to, so a file that
    /// names another host gets none of it. Not beside `key_env` or
    /// `key_file`.
    pub key_store: bool,
    /// How little the model of an endpoint is asked to think before each
    /// reply (`reasoning_effort`), as the service names it, the least first.
    /// A run asks with the first word its model does not refuse, and with
    /// none when it refuses each. Empty: nothing is asked for. At most
    /// `EFFORTS_MOST` words of small letters, digits, `-` and `_`, each at
    /// most `EFFORT_CHARS_MOST` characters. A CLI harness is asked for none
    /// of them.
    pub efforts: Vec<String>,
    /// Whether an endpoint is sent a picture of the window beside its text,
    /// when the window holds fewer than `screenshot.few_elements` elements to
    /// act on or read: for a model that takes pictures. None is sent of a
    /// window with a field for a password or a payment card, or of which
    /// offhand knows that it did not read all. A model that refuses one is
    /// sent no more in that run. Off: text alone. A CLI harness is sent none.
    pub pictures: bool,
    /// The most tokens a reply of `anthropic` may hold, its thinking
    /// included, which that API asks for with each request. A reply that is
    /// cut there ends the run. At least 1, at most `REPLY_TOKENS_MOST`.
    /// Nothing else is asked for it.
    pub reply_tokens: u32,
    /// The longest one reply may take, in milliseconds, before the harness
    /// is ended, or the request given up, and the run with it. At least 1.
    pub reply_millis: u32,
    /// Whether the harness's program for the next reply is started ahead,
    /// while this reply is awaited and its lines run, so that a reply does
    /// not wait for the program to start. Off: the program is started when
    /// its reply is asked for, and prints it as plain text. `codex` is
    /// always started so: its program cannot wait for a turn. An endpoint
    /// has no program.
    pub standby: bool,
    /// Whether one program of `claude` answers every turn of a run, in one
    /// session, so that it is started once, whatever `standby` says. Its model
    /// then still has its earlier turns before it, which the person pays for
    /// with each turn, as far as the service does not keep them ready. Off: a
    /// program for each turn, which knows of the ones before what offhand
    /// tells it. The others are asked as without it.
    pub session: bool,
}

impl Default for Harness {
    fn default() -> Self {
        Self {
            name: HarnessName::None,
            model: String::new(),
            base_url: String::new(),
            key_env: String::new(),
            key_file: PathBuf::new(),
            key_store: false,
            efforts: ["minimal", "low"].map(str::to_owned).into(),
            pictures: false,
            reply_tokens: 16_000,
            reply_millis: 120_000,
            standby: true,
            session: false,
        }
    }
}

impl Harness {
    /// Fails when a value is out of bounds. An error names the setting.
    pub(super) fn check(&self) -> Result<(), Error> {
        let invalid = |why: &str| Err(Error::new(ErrorCode::InvalidConfig, why));
        if self.reply_millis == 0 {
            return invalid("harness.reply_millis must be at least 1");
        }
        if self.reply_tokens == 0 || self.reply_tokens > REPLY_TOKENS_MOST {
            return invalid("harness.reply_tokens must be at least 1 and at most 1000000");
        }
        // The name is handed to the harness's program as one argument, and
        // the agent that offhand serves can edit the config file: a name
        // that reads as an option of that program is none.
        let odd = |c: char| c.is_whitespace() || c.is_control();
        if self.model.starts_with('-') || self.model.chars().any(odd) {
            return invalid(
                "harness.model must be the name of a model: no space, and no `-` at its start",
            );
        }
        if self.model.chars().count() > MODEL_CHARS_MOST {
            return invalid("harness.model must be at most 200 characters");
        }
        if let Err(why) = base_url(&self.base_url) {
            return invalid(&format!("harness.base_url {why}"));
        }
        // The error does not say what the file held: it may be a key.
        let rest = self.key_env.strip_prefix(KEY_ENV_START).unwrap_or_default();
        let named = !rest.is_empty()
            && self.key_env.len() <= KEY_ENV_CHARS_MOST
            && rest.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_');
        if !self.key_env.is_empty() && !named {
            return invalid(
                "harness.key_env must be the name of an environment variable made for offhand, \
                 never the key itself and no variable of another program: `OFFHAND_`, then \
                 letters, digits and `_`, at most 100 characters",
            );
        }
        let word = |word: &String| {
            !word.is_empty()
                && word.len() <= EFFORT_CHARS_MOST
                && word
                    .bytes()
                    .all(|c| matches!(c, b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_'))
        };
        if self.efforts.len() > EFFORTS_MOST || !self.efforts.iter().all(word) {
            return invalid(
                "harness.efforts must be at most 5 words, each of at most 20 small letters, \
                 digits, `-` and `_`, as in `low`",
            );
        }
        // A key in a file goes to the address of its service alone, which the
        // config file cannot change.
        if self.name != HarnessName::Vendor && !self.key_file.as_os_str().is_empty() {
            return invalid("harness.key_file is for a harness.name of `vendor` alone");
        }
        if self.key_store && (!self.key_env.is_empty() || !self.key_file.as_os_str().is_empty()) {
            return invalid(
                "harness.key_store is in place of harness.key_env and harness.key_file, so give \
                 one of the three",
            );
        }
        match self.name {
            HarnessName::None
            | HarnessName::Claude
            | HarnessName::Codex
            | HarnessName::Opencode => Ok(()),
            HarnessName::OpenaiCompatible if self.base_url.is_empty() => invalid(
                "harness.base_url must name the endpoint when harness.name is \
                 `openai-compatible`, as in `https://api.example.com/v1`: offhand has no \
                 endpoint of its own",
            ),
            HarnessName::OpenaiCompatible if self.model.is_empty() => invalid(
                "harness.model must name the model when harness.name is `openai-compatible`: \
                 offhand has no model of its own",
            ),
            HarnessName::Anthropic if self.model.is_empty() => invalid(
                "harness.model must name the model when harness.name is `anthropic`: offhand has \
                 no model of its own",
            ),
            HarnessName::Anthropic
                if self.base_url.is_empty() && self.key_env.is_empty() && !self.key_store =>
            {
                invalid(
                    "harness.key_env must name the variable that holds your key when \
                     harness.name is `anthropic`: `OFFHAND_`, then letters, digits and `_`; or \
                     set harness.key_store = true",
                )
            }
            HarnessName::OpenaiCompatible | HarnessName::Anthropic => Ok(()),
            HarnessName::Vendor => self.vendor_fault().map_or(Ok(()), |why| invalid(&why)),
        }
    }
}

/// Why `url` cannot be `harness.base_url`, in words that follow the name
/// of the setting. Empty is none, which is no fault of its own.
///
/// The window's text goes where this says, so it is read strictly and by
/// its characters alone: the host is letters, digits, `.` and `-`, or an
/// address between `[` and `]`, and what an HTTP client might read another
/// way than this does (a user before `@`, a `\`, an escape in the host) is
/// refused.
fn base_url(url: &str) -> Result<(), &'static str> {
    if url.is_empty() {
        return Ok(());
    }
    if url.len() > URL_CHARS_MOST {
        return Err("must be at most 500 characters");
    }
    let (secure, rest) = match (url.strip_prefix("https://"), url.strip_prefix("http://")) {
        (Some(rest), _) => (true, rest),
        (None, Some(rest)) => (false, rest),
        (None, None) => {
            return Err(
                "must start with `https://`, or with `http://` for a model server on this \
                 computer",
            );
        }
    };
    if url.contains('@') {
        return Err(
            "must hold no `@`: no user and no password goes in it, and the key is in the \
             variable harness.key_env names",
        );
    }
    let (authority, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
    if !path
        .chars()
        .all(|c| c.is_ascii_graphic() && !matches!(c, '?' | '#' | '\\'))
    {
        return Err(
            "must hold no query, no fragment, no `\\` and no space: visible ASCII characters only",
        );
    }
    // An address in brackets has colons of its own; the port follows it.
    let (host, port) = match authority.rfind(']') {
        Some(end) => authority.split_at(end + 1),
        None => authority.split_at(authority.find(':').unwrap_or(authority.len())),
    };
    let name = !host.is_empty()
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-'));
    let inner = host.strip_prefix('[').and_then(|at| at.strip_suffix(']'));
    let address = inner.is_some_and(|inner| {
        !inner.is_empty()
            && inner
                .chars()
                .all(|c| c.is_ascii_hexdigit() || matches!(c, ':' | '.'))
    });
    if !name && !address {
        return Err(
            "must name a host: letters, digits, `.` and `-`, or an address between `[` and `]`",
        );
    }
    let numbered = match port.strip_prefix(':') {
        None => port.is_empty(),
        // `parse` alone would take a `+` before the digits.
        Some(digits) => {
            digits.bytes().all(|c| c.is_ascii_digit())
                && digits.parse::<u16>().is_ok_and(|port| port > 0)
        }
    };
    if !numbered {
        return Err("must give its port as a number from 1 to 65535");
    }
    if !secure && !LOOPBACK.iter().any(|own| host.eq_ignore_ascii_case(own)) {
        return Err(
            "must start with `https://`: `http://` is taken only to this computer itself \
             (`127.0.0.1`, `[::1]`, `localhost`), since every computer on the way reads what it \
             carries",
        );
    }
    Ok(())
}
