//! An HTTP endpoint the person names as the model of `offhand run`: each
//! reply is one `POST` to the chat-completions route under
//! `harness.base_url`, which many model services and local model servers
//! answer as OpenAI's API does. It is asked for the model `harness.model`
//! names, with offhand's rules and the person's notes as the system
//! message and the turn as the user message, the whole answer at once: no
//! tools, no pictures, and of the model's settings only how little it is to
//! think (see `effort`). The reply is the text of
//! the first choice (see `answer`), a model's reply like any other: the loop
//! reads it, and every line of it goes through the session and the gate.
//!
//! `offhand models` asks the same endpoint for its list of models and for one
//! word (see `models`), with nothing of a screen or a task.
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
use std::io::{BufRead as _, BufReader};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use offhand_core::brain::{Model, ModelError, STOP_LOOK, Turn};
use offhand_core::config::{self, HarnessName};
use serde_json::{Value, json};
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

use super::answer;
use super::effort::Efforts;
use super::harness::REPLY_BYTES_MOST;

/// What the endpoint is told asks it.
const USER_AGENT: &str = concat!("offhand/", env!("CARGO_PKG_VERSION"));

/// The routes under `harness.base_url`: a model's reply, and the list of
/// models.
const CHAT: &str = "/chat/completions";
const MODELS: &str = "/models";

/// What one request was answered.
struct Heard {
    status: u16,
    body: Vec<u8>,
    /// How long after the request the first text of a reply that is sent
    /// piece by piece came. None for any other answer.
    first: Option<Duration>,
    /// How long after the request the last of the body came.
    took: Duration,
}

/// What came of an answer, and why the rest did not when it broke off.
type Answer = (Heard, Result<(), ureq::Error>);

/// An endpoint that is asked for each reply of a run.
pub struct OwnKey {
    agent: ureq::Agent,
    /// `harness.base_url`, without a `/` at its end.
    base: String,
    model: String,
    /// How little the model is asked to think.
    efforts: Efforts,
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
            base: settings.base_url.trim_end_matches('/').to_owned(),
            model: settings.model.clone(),
            efforts: Efforts::new(&settings.efforts),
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
    /// One request, or some more on the first turn, for as long as the
    /// model refuses to think as little as it is asked to (see `effort`):
    /// `harness.reply_millis` is for all of them together.
    fn reply(
        &mut self,
        turn: &Turn<'_>,
        stopped: &mut dyn FnMut() -> bool,
    ) -> Result<String, ModelError> {
        let said = [
            json!({ "role": "system", "content": turn.instructions }),
            json!({ "role": "user", "content": turn.message() }),
        ];
        let heard = self.ask(&said, false, stopped)?;
        answer::judge(heard.status, &heard.body, self.keyed())
    }
}

impl OwnKey {
    /// The names of the models the endpoint lists, in its order.
    pub fn models(&self) -> Result<Vec<String>, ModelError> {
        let heard = self.send(MODELS, None, Instant::now() + self.wait, &mut || false)?;
        let mut names = answer::models(heard.status, &heard.body, self.keyed())?;
        if let Ok(Some(key)) = &self.key {
            names.retain(|name| !name.contains(key.as_str()));
        }
        Ok(names)
    }

    /// Asks the model for one word, with nothing of the screen or of a task,
    /// and says how long its first text took to come, and whether it came
    /// before the rest: an endpoint may send its reply whole.
    pub fn first_word(&mut self) -> Result<(Duration, bool), ModelError> {
        let said = [json!({ "role": "user", "content": "Reply with the one word: ready" })];
        let heard = self.ask(&said, true, &mut || false)?;
        if let (200..=299, Some(first)) = (heard.status, heard.first) {
            return Ok((first, true));
        }
        answer::judge(heard.status, &heard.body, self.keyed())?;
        Ok((heard.took, false))
    }

    /// Whether a request holds the key.
    const fn keyed(&self) -> bool {
        matches!(self.key, Ok(Some(_)))
    }

    /// Asks the model to go on from the messages `said`, with the least
    /// thinking it accepts, which may take a request or two more.
    fn ask(
        &mut self,
        said: &[Value],
        stream: bool,
        stopped: &mut dyn FnMut() -> bool,
    ) -> Result<Heard, ModelError> {
        let late = Instant::now() + self.wait;
        loop {
            let mut body = json!({ "model": self.model, "messages": said, "stream": stream });
            if let Some(effort) = self.efforts.word() {
                body["reasoning_effort"] = effort.into();
            }
            let heard = self.send(CHAT, Some(body.to_string()), late, stopped)?;
            if !self.efforts.ask_again(heard.status) {
                return Ok(heard);
            }
        }
    }

    /// Sends `body` to `route` under `harness.base_url`, or asks for what is
    /// there when there is no body, and gives what was answered. The key goes
    /// with either, and nothing is sent when there is none to send. It is sent
    /// beside the wait for it, so that the stop key is
    /// looked at every `STOP_LOOK` while the endpoint holds its answer. A
    /// request that is not answered by `late`, or that is stopped, is given
    /// up: nothing waits for it, and what it is answered after that is not
    /// read.
    fn send(
        &self,
        route: &str,
        body: Option<String>,
        late: Instant,
        stopped: &mut dyn FnMut() -> bool,
    ) -> Result<Heard, ModelError> {
        let key = self.key.clone().map_err(ModelError::Final)?;
        let (agent, route) = (self.agent.clone(), format!("{}{route}", self.base));
        let given_up = Arc::new(AtomicBool::new(false));
        let (send, answered) = mpsc::channel();
        let (keyed, gone) = (key.is_some(), Arc::clone(&given_up));
        let header = key.map(|key| ("authorization", format!("Bearer {key}")));
        thread::spawn(move || {
            let begun = Instant::now();
            let sent = match body {
                Some(body) => {
                    let request = agent.post(route).header("content-type", "application/json");
                    let keyed = header.into_iter();
                    let request = keyed.fold(request, |to, (name, key)| to.header(name, key));
                    request.send(body)
                }
                None => {
                    let (request, keyed) = (agent.get(route), header.into_iter());
                    keyed
                        .fold(request, |to, (name, key)| to.header(name, key))
                        .call()
                }
            };
            let answer = sent.map(|mut answer| {
                let mut heard = Heard {
                    status: answer.status().as_u16(),
                    body: Vec::new(),
                    first: None,
                    took: Duration::ZERO,
                };
                if gone.load(Ordering::Relaxed) {
                    return (heard, Ok(()));
                }
                let whole = answer.body_mut().with_config();
                let mut lines = BufReader::new(whole.limit(REPLY_BYTES_MOST as u64).reader());
                let read = loop {
                    let from = heard.body.len();
                    match lines.read_until(b'\n', &mut heard.body) {
                        Ok(0) => break Ok(()),
                        Ok(_) if heard.first.is_none() => {
                            let first = answer::holds_text(&heard.body[from..]);
                            heard.first = first.then(|| begun.elapsed());
                        }
                        Ok(_) => {}
                        Err(error) => break Err(ureq::Error::from(error)),
                    }
                };
                heard.took = begun.elapsed();
                (heard, read)
            });
            _ = send.send(answer);
        });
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
        whole(answer?, self.wait, keyed)
    }
}

fn too_slow(wait: Duration) -> ModelError {
    let wait = wait.as_millis();
    ModelError::Transient(format!(
        "the endpoint gave no reply in {wait} ms (harness.reply_millis), and the request was \
         given up"
    ))
}

/// What `answer` holds, or why it did not come whole: an
/// error that asking again may mend is `Transient`, and one that a setting
/// or the endpoint must mend is `Final`. With `keyed`, the request held the
/// key, and the error shows nothing the endpoint wrote.
fn whole(
    answer: Result<Answer, ureq::Error>,
    wait: Duration,
    keyed: bool,
) -> Result<Heard, ModelError> {
    let (heard, read) = match answer {
        Ok(answer) => answer,
        Err(ureq::Error::Timeout(_)) => return Err(too_slow(wait)),
        Err(error) => {
            let why = if !keyed {
                answer::shown(error.to_string().as_bytes(), false, ": ")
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
                answer::NOT_SHOWN.to_owned()
            };
            return Err(ModelError::Transient(format!(
                "the endpoint (harness.base_url) was not reached, or its answer broke off{why}"
            )));
        }
    };
    let status = heard.status;
    match read {
        Ok(()) => Ok(heard),
        Err(ureq::Error::BodyExceedsLimit(_)) => Err(ModelError::Final(format!(
            "the endpoint answered {status} with more than the {REPLY_BYTES_MOST} bytes a \
             reply may hold, and the rest was not read"
        ))),
        Err(ureq::Error::Timeout(_)) => Err(too_slow(wait)),
        Err(_) => Err(ModelError::Transient(format!(
            "the endpoint answered {status}, and its answer broke off"
        ))),
    }
}
