//! The two forms of API an endpoint can speak (see `own_key`, which sends
//! what this file writes and hands it what came back): the
//! chat-completions form of OpenAI's API, which many services and local
//! model servers answer in, and Anthropic's Messages API. A form says
//! where a request goes, how the key and the turn are written, and how the
//! reply is read. Neither is sent a tool, and of the model's settings only how
//! little it is to think (see `effort`). A picture goes along only when the
//! loop made one (`Turn::picture`).

use offhand_core::brain::ModelError;
use offhand_core::config::{ANTHROPIC_URL, HarnessName};
use serde_json::{Value, json};

use super::answer;

/// The version of its API that offhand was written for.
const ANTHROPIC_VERSION: &str = "2026-10-21";

/// A form of API.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Api {
    Chat,
    /// With the most tokens a reply may hold, which each request must say.
    Messages {
        reply_tokens: u32,
    },
}

/// What a model is asked.
#[derive(Debug, Clone, Copy)]
pub(super) struct Asked<'a> {
    /// offhand's rules and the person's notes.
    pub rules: Option<&'a str>,
    pub said: &'a str,
    /// The PNG file of a picture that goes before `said`, in base64.
    pub picture: Option<&'a str>,
    /// Whether the reply is to come piece by piece.
    pub stream: bool,
    pub effort: Option<&'a str>,
}

impl Api {
    /// The form of the endpoint `name` stands for, whose replies hold
    /// `reply_tokens` at the most. None for what is no endpoint.
    pub const fn of(name: HarnessName, reply_tokens: u32) -> Option<Self> {
        match name {
            // A service of the list has the form its line in it says.
            HarnessName::None
            | HarnessName::Claude
            | HarnessName::Codex
            | HarnessName::Opencode
            | HarnessName::Vendor => None,
            HarnessName::OpenaiCompatible => Some(Self::Chat),
            HarnessName::Anthropic => Some(Self::Messages { reply_tokens }),
        }
    }

    /// `base_url` without a `/` at its end, or where the service is when the
    /// person named the service and no address.
    pub fn base(self, base_url: &str) -> String {
        match self {
            Self::Messages { .. } if base_url.is_empty() => ANTHROPIC_URL,
            Self::Chat | Self::Messages { .. } => base_url.trim_end_matches('/'),
        }
        .to_owned()
    }

    /// The route of a reply, after the base.
    pub const fn route(self) -> &'static str {
        match self {
            Self::Chat => "/chat/completions",
            Self::Messages { .. } => "/messages",
        }
    }

    /// The route of the list of models. Anthropic's gives 20 unless it is
    /// asked for more.
    pub const fn models(self) -> &'static str {
        match self {
            Self::Chat => "/models",
            Self::Messages { .. } => "/models?limit=1000",
        }
    }

    /// What each request's head holds for this form, the key among it.
    pub fn headers(self, key: Option<&str>) -> Vec<(&'static str, String)> {
        match self {
            Self::Chat => key
                .map(|key| ("authorization", format!("Bearer {key}")))
                .into_iter()
                .collect(),
            Self::Messages { .. } => key
                .map(|key| ("x-api-key", key.to_owned()))
                .into_iter()
                .chain([("anthropic-version", ANTHROPIC_VERSION.to_owned())])
                .collect(),
        }
    }

    pub fn body(self, model: &str, asked: Asked<'_>) -> Value {
        let content = match (asked.picture, self) {
            (None, _) => asked.said.into(),
            (Some(data), Self::Chat) => {
                let url = format!("data:image/png;base64,{data}");
                json!([
                    { "type": "image_url", "image_url": { "url": url } },
                    { "type": "text", "text": asked.said },
                ])
            }
            (Some(data), Self::Messages { .. }) => json!([
                {
                    "type": "image",
                    "source": { "type": "base64", "media_type": "image/png", "data": data },
                },
                { "type": "text", "text": asked.said },
            ]),
        };
        let user = json!({ "role": "user", "content": content });
        let (rules, effort) = (asked.rules, asked.effort);
        match self {
            Self::Chat => {
                let rules = rules.map(|rules| json!({ "role": "system", "content": rules }));
                let said: Vec<Value> = rules.into_iter().chain([user]).collect();
                let mut body = json!({ "model": model, "messages": said, "stream": asked.stream });
                if let Some(effort) = effort {
                    body["reasoning_effort"] = effort.into();
                }
                body
            }
            Self::Messages { reply_tokens } => {
                let mut body = json!({
                    "model": model,
                    "max_tokens": reply_tokens,
                    "messages": [user],
                    "stream": asked.stream,
                });
                if let Some(rules) = rules {
                    body["system"] = rules.into();
                }
                if let Some(effort) = effort {
                    body["output_config"] = json!({ "effort": effort });
                }
                body
            }
        }
    }

    /// The reply in `body`, which the endpoint answered with `status`, or why
    /// it holds none: an error that asking again may mend is `Transient`, and
    /// one that a setting or the endpoint must mend is `Final`. With `keyed`,
    /// the request held the key, and the error shows nothing the endpoint
    /// wrote.
    pub fn reply(self, status: u16, body: &[u8], keyed: bool) -> Result<String, ModelError> {
        let read = answer::json(status, body, keyed)?;
        let starts = || answer::starts(body, keyed);
        let reply = match self {
            Self::Chat => {
                let choice = read.as_ref().and_then(|r| r.pointer("/choices/0"));
                let message = choice.and_then(|choice| choice.get("message"));
                let message = message.ok_or_else(|| {
                    ModelError::Final(format!(
                        "the endpoint answered {status} with what is no chat completion (is \
                         harness.base_url the address of its API?){}",
                        starts()
                    ))
                })?;
                // Some local servers leave out why a whole reply ended.
                let stop = choice.and_then(|choice| choice["finish_reason"].as_str());
                whole_chat(stop.or(Some("stop")))?;
                message["content"].as_str().unwrap_or_default().to_owned()
            }
            Self::Messages { reply_tokens } => {
                let content = read
                    .as_ref()
                    .and_then(|r| Some((r, r["content"].as_array()?)));
                let (message, content) = content.ok_or_else(|| {
                    ModelError::Final(format!(
                        "the endpoint answered {status} with what is no message (is \
                         harness.base_url the address of its API?){}",
                        starts()
                    ))
                })?;
                whole(message["stop_reason"].as_str(), reply_tokens)?;
                // The text alone: a model's thinking is a block of its own.
                let texts = content.iter().filter(|block| block["type"] == "text");
                texts.filter_map(|block| block["text"].as_str()).collect()
            }
        };
        let reply = reply.trim();
        if reply.is_empty() {
            return Err(ModelError::Transient(format!(
                "the endpoint answered {status} with a message that holds no text"
            )));
        }
        Ok(reply.to_owned())
    }
}

/// `whole` for a chat completion, by its `finish_reason`.
pub(super) fn whole_chat(stop: Option<&str>) -> Result<(), ModelError> {
    match stop {
        Some("stop") => Ok(()),
        Some("length") => Err(ModelError::Final(
            "the reply was cut off at the most its endpoint lets it hold".to_owned(),
        )),
        Some("content_filter") => Err(ModelError::Final(
            "the model's service cut the reply off".to_owned(),
        )),
        Some(_) | None => Err(ModelError::Transient(
            "the endpoint did not say that its reply was whole (its `finish_reason` is \
             not `stop`)"
                .to_owned(),
        )),
    }
}

/// Whether a message that ended for the reason `stop` is all the model had
/// to say. One that was cut could end in the middle of a line, and the half
/// of a line can be a line of its own: `click #1` of `click #12`.
pub(super) fn whole(stop: Option<&str>, reply_tokens: u32) -> Result<(), ModelError> {
    match stop {
        Some("end_turn" | "stop_sequence") => Ok(()),
        Some("max_tokens") => Err(ModelError::Final(format!(
            "the reply was cut off at the {reply_tokens} tokens harness.reply_tokens allows, and \
             nothing of it is taken"
        ))),
        Some("model_context_window_exceeded") => Err(ModelError::Final(
            "the turn and the reply were too long for the model, and nothing of the reply is \
             taken"
                .to_owned(),
        )),
        Some("refusal") => Err(ModelError::Final(
            "the model's service refused to answer this turn".to_owned(),
        )),
        Some(_) | None => Err(ModelError::Final(
            "the reply did not end as a whole one does (its `stop_reason` is not `end_turn`), \
             and nothing of it is taken"
                .to_owned(),
        )),
    }
}
