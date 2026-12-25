//! `offhand models`: what the endpoint of the config file has to offer, and
//! how fast it answers. A name or a key that is wrong otherwise shows only
//! when a run fails. It asks as `offhand run` does (see `own_key`), twice:
//! for the list of models, and the model of the config file for one word.
//! Neither question holds anything of a screen or of a task, and each may
//! fail without the other: some endpoints answer and list nothing.

use std::env;
use std::ffi::OsString;
use std::time::Duration;

use offhand_core::brain::ModelError;
use offhand_core::config::Harness;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::text::{quote, shorten, visible};
use serde_json::{Value, json};

use super::key::Stored;
use super::own_key::OwnKey;
use crate::args::ListArgs;
use crate::config_file;
use crate::this_os::keys;

/// The most characters the text shows of the name of a model, or of why
/// there is no answer. `--json` holds the whole.
const SHOWN_CHARS: usize = 300;

/// What the endpoint answered.
pub struct Found {
    base_url: String,
    /// The model of the config file.
    model: String,
    models: Result<Vec<String>, String>,
    /// How long the first word took, and whether the reply was sent piece by
    /// piece, so that this is not the time of the whole.
    word: Result<(Duration, bool), String>,
}

/// Asks the endpoint of the config file, with its key from the environment.
pub fn ask(args: &ListArgs) -> Result<Found, Error> {
    let config = config_file::load(args.config.as_deref())?;
    let stored = |place: &str| keys::stored(&config, place);
    ask_with(&config.harness, &|name| env::var_os(name), &stored)
}

/// `ask`, with the settings `harness`, the variables `variable` gives and the
/// keys `stored` does.
pub(super) fn ask_with(
    harness: &Harness,
    variable: &dyn Fn(&str) -> Option<OsString>,
    stored: Stored<'_>,
) -> Result<Found, Error> {
    let mut endpoint = OwnKey::new(harness, variable, stored).ok_or_else(|| {
        Error::new(
            ErrorCode::Unsupported,
            format!(
                "harness.name is `{}`, and only an endpoint can be asked for its models: set it \
                 to `vendor`, `openai-compatible` or `anthropic`",
                harness.name.word()
            ),
        )
    })?;
    let (_, base_url, model) = harness.endpoint();
    let why = |error| match error {
        ModelError::Transient(why) | ModelError::Final(why) => why,
    };
    Ok(Found {
        base_url: base_url.to_owned(),
        model: model.to_owned(),
        models: endpoint.models().map_err(why),
        word: endpoint.first_word().map_err(why),
    })
}

/// A text of the endpoint's, on one line of the text.
fn shown(text: &str) -> String {
    visible(&shorten(text, SHOWN_CHARS))
}

impl Found {
    /// One of each kind of answer, for the golden file.
    #[cfg(test)]
    pub fn sample() -> Self {
        Self {
            base_url: "https://api.example.com/v1".to_owned(),
            model: "some-model".to_owned(),
            models: Ok(vec!["other".to_owned(), "some-model".to_owned()]),
            word: Ok((Duration::from_millis(412), true)),
        }
    }

    /// Whether both questions were answered.
    pub const fn good(&self) -> bool {
        self.models.is_ok() && self.word.is_ok()
    }

    /// Whether the list holds the model of the config file. None: there is
    /// no list.
    fn listed(&self) -> Option<bool> {
        let models = self.models.as_ref().ok()?;
        Some(models.contains(&self.model))
    }

    pub fn to_text(&self) -> String {
        let model = quote(&self.model, SHOWN_CHARS);
        let mut text = match &self.models {
            Ok(models) => {
                let count = match models.len() {
                    1 => "1 model".to_owned(),
                    count => format!("{count} models"),
                };
                let names = models.iter().map(|name| format!("  {}\n", shown(name)));
                format!(
                    "{count} at {}\n{}",
                    self.base_url,
                    names.collect::<String>()
                )
            }
            Err(why) => format!("{} listed no models: {}\n", self.base_url, shown(why)),
        };
        if self.listed() == Some(false) {
            text.push_str(&format!(
                "the model {model} (harness.model) is not listed\n"
            ));
        }
        text.push_str(&match &self.word {
            Ok((time, true)) => format!("first word of {model} after {} ms\n", time.as_millis()),
            Ok((time, false)) => format!(
                "{model} answered after {} ms, its reply whole and not word by word\n",
                time.as_millis()
            ),
            Err(why) => format!("{model} gave no word: {}\n", shown(why)),
        });
        text
    }

    /// `base_url`; `models`, each by its name, or null and why there are none
    /// as `models_error`; `model`, that of the config file, and whether it is
    /// `listed`; `first_word_ms`, or null and why as `first_word_error`, and
    /// whether the reply was `streamed`.
    pub fn to_json(&self) -> Value {
        let word = self.word.as_ref().ok();
        json!({
            "base_url": self.base_url,
            "models": self.models.as_ref().ok(),
            "models_error": self.models.as_ref().err(),
            "model": self.model,
            "listed": self.listed(),
            "first_word_ms": word.map(|(time, _)| u64::try_from(time.as_millis()).ok()),
            "streamed": word.map(|(_, streamed)| *streamed),
            "first_word_error": self.word.as_ref().err(),
        })
    }
}
