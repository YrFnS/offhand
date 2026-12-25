//! The `[harness]` settings are a contract: their names, defaults and
//! bounds.

use offhand_core::config::{Config, Harness, HarnessName, VENDORS};
use offhand_core::error::ErrorCode;

#[test]
fn no_harness_is_the_default_and_the_golden_file_names_each_key() {
    let config = Config::from_toml("").expect("an empty config is valid");
    let harness = Harness {
        name: HarnessName::None,
        model: String::new(),
        base_url: String::new(),
        key_env: String::new(),
        key_file: std::path::PathBuf::new(),
        key_store: false,
        efforts: vec!["minimal".to_owned(), "low".to_owned()],
        pictures: false,
        reply_tokens: 16_000,
        reply_millis: 120_000,
        standby: true,
        session: false,
    };
    assert_eq!(config.harness, harness);
    let golden = include_str!("golden/defaults.toml");
    let golden: toml::Table = golden.parse().expect("the golden defaults are TOML");
    let named = golden.get("harness").and_then(toml::Value::as_table);
    assert_eq!(named.map(toml::Table::len), Some(12));
}

/// A config that asks an endpoint, with `base_url` and `key_env` as given.
fn endpoint(base_url: &str, key_env: &str) -> String {
    format!(
        "[harness]\nname = \"openai-compatible\"\nmodel = \"some-model\"\n\
         base_url = '{base_url}'\nkey_env = '{key_env}'"
    )
}

#[test]
fn a_file_names_an_endpoint_its_model_and_the_variable_of_its_key() {
    let text = endpoint("https://api.example.com/v1", "OFFHAND_EXAMPLE_KEY");
    let harness = Config::from_toml(&text).expect("a valid config").harness;
    assert_eq!(harness.name, HarnessName::OpenaiCompatible);
    assert_eq!(harness.name.word(), "openai-compatible");
    assert_eq!(harness.base_url, "https://api.example.com/v1");
    assert_eq!(harness.key_env, "OFFHAND_EXAMPLE_KEY");
    // `https` to any host, with a port, an address or no path; `http` to
    // this computer itself, and no key for a server that needs none.
    for (base_url, key_env) in [
        ("https://api.example.com", ""),
        ("https://api.example.com:8443/v1/", "OFFHAND__key2"),
        ("https://192.0.2.7/openai/v1", "OFFHAND_K"),
        ("https://[2001:db8::7]:8443/v1", "OFFHAND_K"),
        ("http://127.0.0.1:11434/v1", ""),
        ("http://localhost:1234/v1", ""),
        ("http://LOCALHOST/v1", ""),
        ("http://[::1]:8000/v1", ""),
    ] {
        let text = endpoint(base_url, key_env);
        assert!(Config::from_toml(&text).is_ok(), "{base_url} {key_env}");
    }
    // An endpoint that is named and not asked is still held to the rules.
    let unused = "[harness]\nbase_url = 'http://example.com/v1'";
    assert!(Config::from_toml(unused).is_err());
}

#[test]
fn an_endpoint_needs_its_address_and_its_model_named() {
    let no_address = "[harness]\nname = \"openai-compatible\"\nmodel = \"some-model\"";
    let no_model = "[harness]\nname = \"openai-compatible\"\nbase_url = 'https://example.com/v1'";
    for (text, message) in [
        (
            no_address,
            "harness.base_url must name the endpoint when harness.name is `openai-compatible`, \
             as in `https://api.example.com/v1`: offhand has no endpoint of its own",
        ),
        (
            no_model,
            "harness.model must name the model when harness.name is `openai-compatible`: \
             offhand has no model of its own",
        ),
    ] {
        let error = Config::from_toml(text).expect_err(text);
        assert_eq!(error.code, ErrorCode::InvalidConfig, "{text}");
        assert_eq!(error.message, message, "{text}");
    }
}

#[test]
fn the_windows_text_goes_to_https_or_to_this_computer_and_to_one_host() {
    let only_here = "harness.base_url must start with `https://`: `http://` is taken only to this \
                     computer itself (`127.0.0.1`, `[::1]`, `localhost`), since every computer \
                     on the way reads what it carries";
    let scheme = "harness.base_url must start with `https://`, or with `http://` for a model \
                  server on this computer";
    let no_user = "harness.base_url must hold no `@`: no user and no password goes in it, and \
                   the key is in the variable harness.key_env names";
    let plain = "harness.base_url must hold no query, no fragment, no `\\` and no space: visible \
                 ASCII characters only";
    let host = "harness.base_url must name a host: letters, digits, `.` and `-`, or an address \
                between `[` and `]`";
    let port = "harness.base_url must give its port as a number from 1 to 65535";
    let long = format!("https://example.com/{}", "a".repeat(481));
    for (base_url, message) in [
        // `http` to another computer, and to names that only look like
        // this one.
        ("http://example.com/v1", only_here),
        ("http://192.168.1.20:11434/v1", only_here),
        ("http://127.0.0.2/v1", only_here),
        ("http://localhost.example.com/v1", only_here),
        ("http://127.0.0.1.example.com/v1", only_here),
        ("http://[::2]/v1", only_here),
        ("ftp://example.com/v1", scheme),
        ("HTTPS://example.com/v1", scheme),
        ("example.com/v1", scheme),
        ("//example.com/v1", scheme),
        // A user, a password, and what would make a client read another
        // host than the one this reads.
        ("https://user@example.com/v1", no_user),
        ("https://user:secret@example.com/v1", no_user),
        ("http://127.0.0.1@example.com/v1", no_user),
        ("https://example.com/v1@example.org", no_user),
        ("https://example.com\\@example.org/v1", no_user),
        ("https://example.com/v1?key=secret", plain),
        ("https://example.com/v1#part", plain),
        ("https://example.com/a b", plain),
        ("https://example.com/a\\b", plain),
        ("https://example.com/caf\u{e9}", plain),
        ("https://", host),
        ("https:///v1", host),
        ("https://example.com?x/v1", host),
        ("https://example.com#x/v1", host),
        ("https://exa mple.com/v1", host),
        ("https://example.com\\evil/v1", host),
        ("https://ex%61mple.com/v1", host),
        ("https://[::1/v1", host),
        ("https://[]/v1", host),
        ("https://example.com:/v1", port),
        ("https://example.com:0/v1", port),
        ("https://example.com:65536/v1", port),
        ("https://example.com:+80/v1", port),
        ("https://example.com:80:80/v1", port),
        ("https://[::1]x/v1", port),
        (
            long.as_str(),
            "harness.base_url must be at most 500 characters",
        ),
    ] {
        let text = endpoint(base_url, "");
        let error = Config::from_toml(&text).expect_err(base_url);
        assert_eq!(error.code, ErrorCode::InvalidConfig, "{base_url}");
        assert_eq!(error.message, message, "{base_url}");
    }
    let most = format!("https://example.com/{}", "a".repeat(480));
    assert!(Config::from_toml(&endpoint(&most, "")).is_ok());
}

#[test]
fn the_file_names_the_variable_of_a_key_and_never_holds_the_key() {
    let message = "harness.key_env must be the name of an environment variable made for offhand, \
                   never the key itself and no variable of another program: `OFFHAND_`, then \
                   letters, digits and `_`, at most 100 characters";
    let long = format!("OFFHAND_{}", "K".repeat(93));
    for key_env in [
        // A key written where the name belongs, one of them shaped as a
        // name is.
        "sk-made-up-0123",
        "sk_made_up_0123456789abcXYZ",
        // A variable of another program, whose value the file would send
        // to the host it names.
        "GITHUB_TOKEN",
        "AWS_SECRET_ACCESS_KEY",
        "PATH",
        "offhand_key",
        "MY_OFFHAND_KEY",
        "OFFHAND_",
        "OFFHAND_MY KEY",
        "OFFHAND_KEY=value",
        "$OFFHAND_KEY",
        &long,
    ] {
        let text = endpoint("https://example.com/v1", key_env);
        let error = Config::from_toml(&text).expect_err(key_env);
        assert_eq!(error.code, ErrorCode::InvalidConfig, "{key_env}");
        // The error says what is wrong and not what the file held, which
        // may be a key written there by mistake.
        assert_eq!(error.message, message, "{key_env}");
        let rule = key_env == "OFFHAND_";
        assert!(rule || !format!("{error:?}").contains(key_env), "{error:?}");
    }
    let most = format!("OFFHAND_{}", "K".repeat(92));
    let most = endpoint("https://example.com/v1", &most);
    assert!(Config::from_toml(&most).is_ok());
}

#[test]
fn a_file_names_the_harness_its_model_and_how_long_a_reply_may_take() {
    let text = "[harness]\nname = \"claude\"\nmodel = \"haiku\"\nreply_millis = 5000";
    let harness = Config::from_toml(text).expect("a valid config").harness;
    assert_eq!(harness.name, HarnessName::Claude);
    assert_eq!(
        (harness.model.as_str(), harness.reply_millis),
        ("haiku", 5000)
    );
    // Each name is written as its word.
    for name in [HarnessName::None, HarnessName::Claude, HarnessName::Codex] {
        let text = format!("[harness]\nname = \"{}\"", name.word());
        assert_eq!(
            Config::from_toml(&text).map(|config| config.harness.name),
            Ok(name)
        );
    }
}

#[test]
fn a_file_turns_the_program_started_ahead_off() {
    let text = "[harness]\nstandby = false";
    let harness = Config::from_toml(text).expect("a valid config").harness;
    assert!(!harness.standby);
    let error = Config::from_toml("[harness]\nstandby = 1").expect_err("no number");
    assert_eq!(error.code, ErrorCode::InvalidConfig);
}

#[test]
fn a_value_out_of_bounds_is_refused_by_name() {
    let long = format!("[harness]\nmodel = \"{}\"", "m".repeat(201));
    for (text, message) in [
        (
            "[harness]\nreply_millis = 0",
            "harness.reply_millis must be at least 1",
        ),
        // A model's name is one argument of the harness's program, and
        // none of that program's options.
        (
            "[harness]\nmodel = \"--dangerously-skip-permissions\"",
            "harness.model must be the name of a model: no space, and no `-` at its start",
        ),
        (
            "[harness]\nmodel = \"haiku --tools default\"",
            "harness.model must be the name of a model: no space, and no `-` at its start",
        ),
        (
            "[harness]\nmodel = \"a\\nb\"",
            "harness.model must be the name of a model: no space, and no `-` at its start",
        ),
        (&long, "harness.model must be at most 200 characters"),
    ] {
        let error = Config::from_toml(text).expect_err(text);
        assert_eq!(error.code, ErrorCode::InvalidConfig, "{text}");
        assert_eq!(error.message, message, "{text}");
    }
    let most = format!("[harness]\nmodel = \"{}\"", "m".repeat(200));
    assert!(Config::from_toml(&most).is_ok());
}

#[test]
fn a_typo_in_the_table_is_an_error() {
    for text in [
        "[harness]\nnam = \"claude\"",
        // A harness offhand does not know, and a known one written
        // another way.
        "[harness]\nname = \"gemini\"",
        "[harness]\nname = \"Codex\"",
        "[harness]\nname = \"\"",
    ] {
        let error = Config::from_toml(text).expect_err(text);
        assert_eq!(error.code, ErrorCode::InvalidConfig, "{text}");
    }
}

#[test]
fn the_efforts_are_a_few_plain_words() {
    let read = |list: &str| Config::from_toml(&format!("[harness]\nefforts = {list}"));
    for (list, words) in [("[]", 0), ("['none', 'x-high_2']", 2)] {
        let harness = read(list).expect("a valid config").harness;
        assert_eq!(harness.efforts.len(), words);
    }
    assert!(read(&format!("['{}']", "a".repeat(20))).is_ok());
    let long = format!("['{}']", "a".repeat(21));
    for list in [
        "['']",
        "['Low']",
        "['very low']",
        "['a','b','c','d','e','f']",
        &long,
    ] {
        let error = read(list).expect_err(list);
        assert_eq!(error.code, ErrorCode::InvalidConfig, "{list}");
        assert!(
            error.message.starts_with("harness.efforts must be"),
            "{list}"
        );
    }
}

#[test]
fn anthropic_needs_a_model_and_a_key_and_no_address() {
    let read = |rest: &str| Config::from_toml(&format!("[harness]\nname = 'anthropic'\n{rest}"));
    let named = "model = 'some-model'\nkey_env = 'OFFHAND_K'";
    let harness = read(named).expect("a valid config").harness;
    assert_eq!(harness.name, HarnessName::Anthropic);
    assert_eq!(harness.name.word(), "anthropic");
    // Another place that answers as it does may need no key.
    let elsewhere = "model = 'some-model'\nbase_url = 'http://127.0.0.1:9/v1'";
    assert!(read(elsewhere).is_ok());
    for (text, setting) in [
        ("key_env = 'OFFHAND_K'", "harness.model must"),
        ("model = 'some-model'", "harness.key_env must"),
        (
            "model = 'm'\nkey_env = 'ANTHROPIC_API_KEY'",
            "harness.key_env must",
        ),
        ("reply_tokens = 0", "harness.reply_tokens must"),
        ("reply_tokens = 1000001", "harness.reply_tokens must"),
    ] {
        let error = read(text).expect_err(text);
        assert_eq!(error.code, ErrorCode::InvalidConfig, "{text}");
        assert!(error.message.starts_with(setting), "{}", error.message);
    }
}

#[test]
fn a_service_of_the_list_is_named_with_its_model() {
    let read = |rest: &str| Config::from_toml(&format!("[harness]\nname = 'vendor'\n{rest}"));
    for vendor in VENDORS {
        // The model's own name may hold a `:` and a `/`.
        let text = format!(
            "model = '{}:some/model:free'\nkey_file = 'keys'",
            vendor.word
        );
        let harness = read(&text).expect("a valid config").harness;
        let wanted = (vendor.speaks, vendor.base_url, "some/model:free");
        assert_eq!(harness.endpoint(), wanted);
        // The address keeps to the rules a person's own one is held to.
        let own = endpoint(vendor.base_url, "");
        assert!(Config::from_toml(&own).is_ok(), "{}", vendor.word);
        assert!(vendor.base_url.starts_with("https://"));
    }
    assert!(read("model = 'openai:m'\nkey_env = 'OFFHAND_K'").is_ok());
    let named = "harness.model must be a service and its model";
    for (text, says) in [
        ("key_file = 'k'", named),
        ("model = 'some-model'\nkey_file = 'k'", named),
        ("model = 'openai:'\nkey_file = 'k'", named),
        ("model = 'OpenAI:m'\nkey_file = 'k'", named),
        ("model = 'nobody:m'\nkey_file = 'k'", named),
        ("model = 'openai:m'", "harness.key_env or harness.key_file"),
        (
            "model = 'openai:m'\nkey_file = 'k'\nkey_env = 'OFFHAND_K'",
            "harness.key_env or harness.key_file",
        ),
        (
            "model = 'openai:m'\nkey_file = 'k'\nbase_url = 'https://example.com'",
            "harness.base_url must be empty",
        ),
    ] {
        let error = read(text).expect_err(text);
        assert_eq!(error.code, ErrorCode::InvalidConfig, "{text}");
        assert!(error.message.starts_with(says), "{}", error.message);
    }
}

#[test]
fn a_key_file_goes_with_no_address_the_file_can_choose() {
    let text = endpoint("https://example.com/v1", "") + "\nkey_file = 'keys'";
    let error = Config::from_toml(&text).expect_err("the key could go anywhere");
    assert!(error.message.starts_with("harness.key_file is for"));
    // A `:` in the name of a model is no service elsewhere.
    let local = endpoint("http://127.0.0.1:9/v1", "").replace("some-model", "openai:8b");
    let harness = Config::from_toml(&local).expect("a valid config").harness;
    let wanted = "http://127.0.0.1:9/v1";
    assert_eq!(
        harness.endpoint(),
        (HarnessName::OpenaiCompatible, wanted, "openai:8b")
    );
}

/// The key goes to the host it is stored for, so an address in the file is no
/// way to have it sent elsewhere.
#[test]
fn a_stored_key_is_for_the_host_of_the_endpoint() {
    let place = |text: &str| {
        let config = Config::from_toml(&format!("[harness]\nkey_store = true\n{text}"));
        config.map(|config| config.harness.place())
    };
    let own = |place: &str| Ok(Some(place.to_owned()));
    let service = "name = 'vendor'\nmodel = 'groq:m'";
    assert_eq!(place(service), own("api.groq.com"));
    let named = "name = 'anthropic'\nmodel = 'm'";
    assert_eq!(place(named), own("api.anthropic.com"));
    let other = "name = 'openai-compatible'\nmodel = 'm'\nbase_url = 'https://A.example:8/v1'";
    assert_eq!(place(other), own("a.example:8"));
    assert_eq!(place("name = 'claude'"), Ok(None));
    for more in ["key_env = 'OFFHAND_K'", "key_file = 'k'"] {
        let error = place(&format!("{service}\n{more}")).expect_err(more);
        let instead = "harness.key_store is in place of";
        assert!(error.message.starts_with(instead), "{more}: {error}");
    }
}
