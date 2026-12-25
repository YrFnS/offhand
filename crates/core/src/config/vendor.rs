//! The services a person can name in one word, `harness.model =
//! "openai:some-model"`, with no address to write by hand. The list holds
//! where each is and which form of API it speaks, and no model: that part
//! is the person's. A key that goes with such a name goes to the address
//! here and to no other, so a config file cannot send it elsewhere.

use super::harness::{Harness, HarnessName};

/// Where Anthropic's own API is.
pub const ANTHROPIC_URL: &str = "https://api.anthropic.com/v1";

/// A service of the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Vendor {
    /// The word before the `:`.
    pub word: &'static str,
    /// What `harness.base_url` would be for it.
    pub base_url: &'static str,
    /// The endpoint of `harness.name` whose form of API it speaks.
    pub speaks: HarnessName,
}

const fn openai(word: &'static str, base_url: &'static str) -> Vendor {
    Vendor {
        word,
        base_url,
        speaks: HarnessName::OpenaiCompatible,
    }
}

/// Every service of the list, by its word in order of the alphabet.
pub const VENDORS: [Vendor; 6] = [
    Vendor {
        word: "anthropic",
        base_url: ANTHROPIC_URL,
        speaks: HarnessName::Anthropic,
    },
    openai(
        "gemini",
        "https://generativelanguage.googleapis.com/v1beta/openai",
    ),
    openai("groq", "https://api.groq.com/openai/v1"),
    openai("mistral", "https://api.mistral.ai/v1"),
    openai("openai", "https://api.openai.com/v1"),
    openai("openrouter", "https://openrouter.ai/api/v1"),
];

impl Harness {
    /// The service and the model `harness.model` names as `vendor:model`,
    /// when `harness.name` is `vendor`. None when it names no service of the
    /// list, or no model of it.
    pub fn vendor(&self) -> Option<(&'static Vendor, &str)> {
        if self.name != HarnessName::Vendor {
            return None;
        }
        let (word, model) = self.model.split_once(':')?;
        let vendor = VENDORS.iter().find(|vendor| vendor.word == word)?;
        (!model.is_empty()).then_some((vendor, model))
    }

    /// What is asked: which endpoint it answers as, its address and the name
    /// of the model there, with a `vendor:model` taken apart.
    pub fn endpoint(&self) -> (HarnessName, &str, &str) {
        self.vendor().map_or(
            (self.name, &self.base_url, &self.model),
            |(vendor, model)| (vendor.speaks, vendor.base_url, model),
        )
    }

    /// What is wrong with a `harness.name` of `vendor`, in the words of the
    /// error. None when nothing is.
    pub(super) fn vendor_fault(&self) -> Option<String> {
        let words: Vec<&str> = VENDORS.iter().map(|vendor| vendor.word).collect();
        if self.vendor().is_none() {
            return Some(format!(
                "harness.model must be a service and its model when harness.name is `vendor`, \
                 as in `openai:<model>`. The services are {}",
                words.join(", ")
            ));
        }
        if !self.base_url.is_empty() {
            return Some(
                "harness.base_url must be empty when harness.name is `vendor`: the service in \
                 harness.model says where it is"
                    .to_owned(),
            );
        }
        let one = self.key_env.is_empty() != self.key_file.as_os_str().is_empty();
        (!one).then(|| {
            "harness.key_env or harness.key_file must say where your key is when harness.name \
             is `vendor`, and not both"
                .to_owned()
        })
    }
}
