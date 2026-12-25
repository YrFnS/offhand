//! The key of a service is read from a file that is the person's alone, and
//! no reason for there being none holds a part of the file.

use std::ffi::OsString;
use std::fs;
use std::path::PathBuf;

use offhand_core::config::{Harness, HarnessName};
use offhand_core::error::{Error, ErrorCode};

use super::key::{key, no_store};

const FILE: &str = "# my keys\n\nopenai = sk-made-up-1\n groq=sk-made-up-2 \nmistral =\n\
                    openrouter = sk made up\nnonsense\n";

/// A key file with `text`, in a folder of its own, which goes with it.
struct Keys(PathBuf);

impl Keys {
    fn new(name: &str, text: &str, mode: u32) -> Self {
        let name = format!("offhand-run-key-{}-{name}", std::process::id());
        let file = std::env::temp_dir().join(name);
        fs::write(&file, text).expect("the temporary folder takes a file");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let mode = fs::Permissions::from_mode(mode);
            fs::set_permissions(&file, mode).expect("the mode of an own file");
        }
        #[cfg(not(unix))]
        let _ = mode;
        Self(file)
    }

    fn of(&self, vendor: &str) -> Result<Option<String>, String> {
        let settings = Harness {
            name: HarnessName::Vendor,
            model: format!("{vendor}:some-model"),
            key_file: self.0.clone(),
            ..Harness::default()
        };
        let none = |name: &str| -> Option<OsString> { panic!("{name} was read") };
        key(&settings, &none, &no_store)
    }
}

impl Drop for Keys {
    fn drop(&mut self) {
        _ = fs::remove_file(&self.0);
    }
}

#[cfg(unix)]
#[test]
fn a_private_file_gives_each_service_its_own_key() {
    for mode in [0o600, 0o400] {
        let keys = Keys::new(&format!("own-{mode:o}"), FILE, mode);
        assert_eq!(keys.of("openai"), Ok(Some("sk-made-up-1".to_owned())));
        assert_eq!(keys.of("groq"), Ok(Some("sk-made-up-2".to_owned())));
    }
    let keys = Keys::new("lines", FILE, 0o600);
    for (vendor, says) in [
        ("anthropic", "holds no line `anthropic = <your key>`"),
        ("mistral", "holds no key after `mistral =`"),
        ("openrouter", "holds no key after `openrouter =`"),
    ] {
        let why = keys.of(vendor).expect_err(vendor);
        assert!(why.contains(says), "{why}");
        assert!(!why.contains("sk") && !why.contains("nonsense"), "{why}");
        assert!(why.ends_with("Nothing was sent"), "{why}");
    }
}

#[cfg(unix)]
#[test]
fn a_file_that_others_can_open_gives_no_key() {
    for mode in [0o644, 0o640, 0o604, 0o620, 0o601] {
        let keys = Keys::new(&format!("others-{mode:o}"), FILE, mode);
        let why = keys.of("openai").expect_err("others can open it");
        assert!(why.contains("can be opened by others than you"), "{why}");
        assert!(why.contains(&format!("{mode:03o}")), "{why}");
        assert!(!why.contains("sk-made-up"), "{why}");
    }
}

#[cfg(not(unix))]
#[test]
fn no_key_is_taken_from_a_file_here() {
    let keys = Keys::new("other-system", FILE, 0);
    let why = keys.of("openai").expect_err("who can open it is not known");
    assert!(why.contains("is not read on this system"), "{why}");
}

#[test]
fn a_file_that_is_not_there_or_is_none_gives_no_key() {
    let gone = Keys(std::env::temp_dir().join("offhand-run-key-that-is-not-there"));
    assert!(gone.of("openai").unwrap_err().contains("cannot be read"));
    let settings = Harness {
        name: HarnessName::Vendor,
        model: "openai:some-model".to_owned(),
        key_file: std::env::temp_dir(),
        ..Harness::default()
    };
    let why = key(&settings, &|_| None, &no_store).unwrap_err();
    assert!(why.contains("is no file"), "{why}");
}

#[test]
fn a_service_can_have_its_key_in_a_variable_too() {
    let settings = Harness {
        name: HarnessName::Vendor,
        model: "openai:some-model".to_owned(),
        key_env: "OFFHAND_K".to_owned(),
        ..Harness::default()
    };
    let named = |name: &str| (name == "OFFHAND_K").then(|| OsString::from(" sk-made-up "));
    assert_eq!(
        key(&settings, &named, &no_store),
        Ok(Some("sk-made-up".to_owned()))
    );
}

/// The host is the one the endpoint is at, whatever else the config file says.
#[test]
fn a_stored_key_goes_to_the_host_it_was_stored_for_alone() {
    let none = |name: &str| -> Option<OsString> { panic!("{name} was read") };
    let of = |name, base_url: &str, model: &str| {
        let settings = Harness {
            name,
            base_url: base_url.to_owned(),
            model: model.to_owned(),
            key_store: true,
            ..Harness::default()
        };
        key(&settings, &none, &|place| match place {
            "api.openai.com" => Ok(Some("sk-made-up".to_owned())),
            "api.groq.com" => Ok(Some("sk made up".to_owned())),
            "api.mistral.ai" => Err(Error::new(ErrorCode::Io, "it is locked")),
            _ => Ok(None),
        })
    };
    let own = Ok(Some("sk-made-up".to_owned()));
    assert_eq!(of(HarnessName::Vendor, "", "openai:m"), own);
    let compatible = HarnessName::OpenaiCompatible;
    assert_eq!(of(compatible, "https://API.openai.com/v1", "m"), own);
    for (name, base_url, model, says) in [
        (
            compatible,
            "https://evil.example/v1",
            "m",
            "no key for evil.example",
        ),
        (
            compatible,
            "https://api.openai.com.evil.example/v1",
            "m",
            "no key for",
        ),
        (
            compatible,
            "https://api.openai.com:444/v1",
            "m",
            "no key for",
        ),
        (
            HarnessName::Anthropic,
            "",
            "m",
            "no key for api.anthropic.com",
        ),
        (HarnessName::Vendor, "", "groq:m", "is no key"),
        (HarnessName::Vendor, "", "mistral:m", "it is locked"),
    ] {
        let why = of(name, base_url, model).unwrap_err();
        assert!(
            why.contains(says) && why.ends_with("Nothing was sent"),
            "{why}"
        );
        assert!(!why.contains("made up"), "{why}");
    }
}
