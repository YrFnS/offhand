//! An HTTP endpoint the person names as the model of `offhand run`: each
//! reply is one `POST` to the chat-completions route under
//! `harness.base_url`, which many model services and local model servers
//! answer as OpenAI's API does. It is asked for the model `harness.model`
//! names, with offhand's rules and the person's notes as the system
//! message and the turn as the user message, the whole answer at once: no
//! tools, no pictures, no setting of the model's. The reply is the text of
//! the first choice, a model's reply like any other: the loop reads it, and
//! every line of it goes through the session and the gate.
//!
//! This file is the one place of offhand that opens a connection to
//! another computer (`crates/core/tests/network_rules.rs`). Where the
//! window's text goes:
//!
//! - To the host of `harness.base_url` and no other. The config refuses a
//!   URL that is not `https`, but for `http` to this computer itself. An
//!   answer that sends the request on to another address is not followed,
//!   and ends the reply.
//! - Through no proxy. The client would take one from the environment
//!   (`HTTPS_PROXY`, `ALL_PROXY`), where the person did not name it to
//!   offhand, so that is turned off.
//!
//! The key is read from the environment variable `harness.key_env` names
//! and is sent in the `Authorization` header of that request alone. It is
//! in no argument, no file and no log, and offhand writes it into no
//! output. An endpoint may say a key back in its answer, in a form no
//! search of the answer is sure to find, so while a key is sent an error
//! shows nothing the endpoint wrote: the status of its answer, and of a
//! connection that broke only words that are the client's own. With no
//! variable named, no such header is sent, and an error shows the start of
//! the answer.

use std::ffi::OsString;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use offhand_core::brain::{Model, ModelError, STOP_LOOK, Turn};
use offhand_core::config::{self, HarnessName};
use offhand_core::text::printable;
use serde_json::{Value, json};
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

use super::harness::REPLY_BYTES_MOST;

/// The most characters an error shows of what the endpoint answered.
const SHOWN_CHARS_MOST: usize = 200;

/// What an error says in place of what the endpoint wrote, when the
/// request held the key.
const NOT_SHOWN: &str = ". The rest is not shown while a key is sent (harness.key_env), since an \
                         answer may say the key back";

/// What the endpoint is told asks it.
const USER_AGENT: &str = concat!("offhand/", env!("CARGO_PKG_VERSION"));

/// The status of an answer, and its body or why that could not be read.
type Answer = (u16, Result<Vec<u8>, ureq::Error>);

/// An endpoint that is asked for each reply of a run.
pub struct OwnKey {
    agent: ureq::Agent,
    /// The chat-completions route under `harness.base_url`.
    route: String,
    model: String,
    /// The key, none when no variable is named, or why there is none to
    /// send. Never printed: this type has no `Debug`.
    key: Result<Option<String>, String>,
    /// The longest one reply may take.
    wait: Duration,
}

impl OwnKey {
    /// The model that asks the endpoint `settings` names, with the key that
    /// `variable` gives for the name of an environment variable. None when
    /// they name a harness or nothing. A key that is missing makes a model
    /// all the same: its first reply says what is missing, and sends
    /// nothing.
    pub fn new(
        settings: &config::Harness,
        variable: &dyn Fn(&str) -> Option<OsString>,
    ) -> Option<Self> {
        match settings.name {
            HarnessName::None | HarnessName::Claude | HarnessName::Codex => return None,
            HarnessName::OpenaiCompatible => {}
        }
        let wait = Duration::from_millis(settings.reply_millis.into());
        // The system's own TLS and its own roots (see `Cargo.toml`).
        let tls = TlsConfig::builder()
            .provider(TlsProvider::NativeTls)
            .root_certs(RootCerts::PlatformVerifier)
            .build();
        let agent = ureq::Agent::config_builder()
            .proxy(None)
            .max_redirects(0)
            .https_only(settings.base_url.starts_with("https://"))
            // An answer with an error status is read here, for its status.
            .http_status_as_error(false)
            .timeout_global(Some(wait))
            .user_agent(USER_AGENT)
            .tls_config(tls)
            .build();
        Some(Self {
            agent: agent.into(),
            route: format!(
                "{}/chat/completions",
                settings.base_url.trim_end_matches('/')
            ),
            model: settings.model.clone(),
            key: key(&settings.key_env, variable),
            wait,
        })
    }
}

/// The key in the variable `name`, without the blank at either end; none
/// for no name; or why the variable gives no key, in words that hold
/// nothing of its value.
fn key(name: &str, variable: &dyn Fn(&str) -> Option<OsString>) -> Result<Option<String>, String> {
    if name.is_empty() {
        return Ok(None);
    }
    let Some(value) = variable(name) else {
        return Err(format!(
            "the environment has no variable `{name}` (harness.key_env), which is to hold the \
             key of the endpoint, and nothing was sent"
        ));
    };
    let value = value.to_str().map(str::trim).unwrap_or_default();
    // What a header can carry, so that no error of the client's speaks of
    // the value.
    if value.is_empty() || !value.bytes().all(|c| c.is_ascii_graphic()) {
        return Err(format!(
            "the variable `{name}` (harness.key_env) holds no key: it is empty, or holds a \
             character that is not visible ASCII. Nothing was sent"
        ));
    }
    Ok(Some(value.to_owned()))
}

impl Model for OwnKey {
    /// One request, sent beside the wait for it, so that the stop key is
    /// looked at every `STOP_LOOK` while the endpoint holds its answer. A
    /// request that is late or stopped is given up: nothing waits for it,
    /// and what it is answered after that is not read.
    fn reply(
        &mut self,
        turn: &Turn<'_>,
        stopped: &mut dyn FnMut() -> bool,
    ) -> Result<String, ModelError> {
        let key = self.key.clone().map_err(ModelError::Final)?;
        let body = json!({
            "model": self.model,
            "messages": [
                { "role": "system", "content": turn.instructions },
                { "role": "user", "content": turn.message() },
            ],
            "stream": false,
        });
        let (agent, route, body) = (self.agent.clone(), self.route.clone(), body.to_string());
        let given_up = Arc::new(AtomicBool::new(false));
        let (send, answered) = mpsc::channel();
        let (header, gone) = (key.clone(), Arc::clone(&given_up));
        thread::spawn(move || {
            let mut request = agent.post(route).header("content-type", "application/json");
            if let Some(key) = header {
                request = request.header("authorization", format!("Bearer {key}"));
            }
            let answer = request.send(body).map(|mut answer| {
                let status = answer.status().as_u16();
                if gone.load(Ordering::Relaxed) {
                    return (status, Ok(Vec::new()));
                }
                let most = REPLY_BYTES_MOST as u64;
                let whole = answer.body_mut().with_config().limit(most);
                (status, whole.read_to_vec())
            });
            _ = send.send(answer);
        });
        let late = Instant::now() + self.wait;
        let answer: Result<Result<Answer, ureq::Error>, ModelError> = loop {
            let left = late.saturating_duration_since(Instant::now());
            match answered.recv_timeout(left.min(STOP_LOOK)) {
                Ok(answer) => break Ok(answer),
                Err(_) if stopped() => {
                    let said = "the person stopped the session while the endpoint was asked, and \
                                its answer is not read";
                    break Err(ModelError::Final(said.to_owned()));
                }
                Err(mpsc::RecvTimeoutError::Timeout) if !left.is_zero() => {}
                Err(mpsc::RecvTimeoutError::Timeout | mpsc::RecvTimeoutError::Disconnected) => {
                    break Err(too_slow(self.wait));
                }
            }
        };
        given_up.store(true, Ordering::Relaxed);
        judge(answer?, self.wait, key.is_some())
    }
}

fn too_slow(wait: Duration) -> ModelError {
    let wait = wait.as_millis();
    ModelError::Transient(format!(
        "the endpoint gave no reply in {wait} ms (harness.reply_millis), and the request was \
         given up"
    ))
}

/// The reply in `answer`, or why it holds none: an error that asking again
/// may mend is `Transient`, and one that a setting or the endpoint must
/// mend is `Final`. With `keyed`, the request held the key, and the error
/// shows nothing the endpoint wrote.
fn judge(
    answer: Result<Answer, ureq::Error>,
    wait: Duration,
    keyed: bool,
) -> Result<String, ModelError> {
    let (status, body) = match answer {
        Ok(answer) => answer,
        Err(ureq::Error::Timeout(_)) => return Err(too_slow(wait)),
        Err(error) => {
            let why = if !keyed {
                shown(error.to_string().as_bytes(), false, ": ")
            } else if let ureq::Error::Io(error) = &error {
                // The standard library's name of the kind, not the text.
                format!(": {}", error.kind())
            } else if let ureq::Error::HostNotFound | ureq::Error::ConnectionFailed = error {
                // The client's own words for a host it did not find or reach.
                format!(": {error}")
            } else if let ureq::Error::NativeTls(_) = error {
                // The words of the TLS library may name what a certificate holds.
                ": no secure connection (TLS) was set up".to_owned()
            } else {
                // Any other error may quote what the client was answered.
                NOT_SHOWN.to_owned()
            };
            return Err(ModelError::Transient(format!(
                "the endpoint (harness.base_url) was not reached, or its answer broke off{why}"
            )));
        }
    };
    let body = match body {
        Ok(body) => body,
        Err(ureq::Error::BodyExceedsLimit(_)) => {
            return Err(ModelError::Final(format!(
                "the endpoint answered {status} with more than the {REPLY_BYTES_MOST} bytes a \
                 reply may hold, and the rest was not read"
            )));
        }
        Err(ureq::Error::Timeout(_)) => return Err(too_slow(wait)),
        Err(_) => {
            return Err(ModelError::Transient(format!(
                "the endpoint answered {status}, and its answer broke off"
            )));
        }
    };
    let starts = shown(&body, keyed, ". Its answer starts: ");
    match status {
        200..=299 => {}
        300..=399 => {
            return Err(ModelError::Final(format!(
                "the endpoint answered {status}, which sends the request on to another address, \
                 and offhand follows none: the window's text goes only to the host \
                 harness.base_url names"
            )));
        }
        // The service was busy, or broke: asking again may work.
        408 | 429 | 500..=599 => {
            return Err(ModelError::Transient(format!(
                "the endpoint answered {status}{starts}"
            )));
        }
        _ => {
            return Err(ModelError::Final(format!(
                "the endpoint answered {status}{starts}"
            )));
        }
    }
    let read: Option<Value> = serde_json::from_slice(&body).ok();
    let Some(message) = read
        .as_ref()
        .and_then(|read| read.pointer("/choices/0/message"))
    else {
        return Err(ModelError::Final(format!(
            "the endpoint answered {status} with what is no chat completion (is \
             harness.base_url the address of its API?){starts}"
        )));
    };
    let reply = message["content"].as_str().unwrap_or_default().trim();
    if reply.is_empty() {
        return Err(ModelError::Transient(format!(
            "the endpoint answered {status} with a message that holds no text"
        )));
    }
    Ok(reply.to_owned())
}

/// `intro` and the first `SHOWN_CHARS_MOST` characters of `text`, each
/// that could end or reorder a line as its escape. Nothing for no text,
/// and with `keyed` no character of it: the endpoint wrote `text`, and may
/// have written the key into it in any form.
fn shown(text: &[u8], keyed: bool, intro: &str) -> String {
    let text = String::from_utf8_lossy(text);
    let text = text.trim();
    if text.is_empty() {
        String::new()
    } else if keyed {
        NOT_SHOWN.to_owned()
    } else {
        let cut: String = text.chars().take(SHOWN_CHARS_MOST).collect();
        format!("{intro}{}", printable(&cut))
    }
}
