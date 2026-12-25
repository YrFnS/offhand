//! `offhand run` appends its step timing log while `timing.log` is on, and
//! the log holds no text of the screen, the model, the task or the lines.

use std::fs;
use std::path::PathBuf;

use offhand_core::config::Config;
use offhand_core::error::ErrorCode;
use offhand_core::perception::{Capabilities, Role};
use offhand_core::platform::fake::FakePlatform;
use offhand_core::platform::{ElementHandle, Platform, RawElement};
use serde_json::{Value, json};

use super::config_tests::run_with;
use super::{Outcome, run_on};
use crate::args::{Cli, parse};
use crate::test_desktop::window;

/// A log file in the temporary folder, removed when the test ends.
struct Log(PathBuf);

impl Log {
    fn new(test: &str) -> Self {
        let name = format!("offhand-run-timing-{}-{test}.jsonl", std::process::id());
        let file = std::env::temp_dir().join(name);
        _ = fs::remove_file(&file);
        Self(file)
    }

    /// The name of the file, which the config takes from its own folder.
    fn name(&self) -> String {
        let name = self.0.file_name().expect("a file name");
        name.to_string_lossy().into_owned()
    }

    /// Each line of the log, as JSON.
    fn records(&self) -> Vec<Value> {
        let text = fs::read_to_string(&self.0).expect("the log was written");
        let record = |line: &str| serde_json::from_str(line).expect(line);
        text.lines().map(record).collect()
    }
}

impl Drop for Log {
    fn drop(&mut self) {
        _ = fs::remove_file(&self.0);
    }
}

/// One window of the app "mail", with the keyboard: a password field that
/// holds a value, a button and a field to type in.
fn with_password() -> FakePlatform {
    let element =
        |handle: u64, role: Role, name: &str| RawElement::new(ElementHandle(handle), role, name);
    let mut password = element(2, Role::TextField, "Password");
    password.state.password = true;
    password.value = Some("secret-password".to_owned());
    let mut sign_in = element(3, Role::Button, "Sign in");
    sign_in.capabilities = Capabilities {
        press: true,
        ..Capabilities::default()
    };
    let mut note = element(4, Role::TextField, "Note");
    note.capabilities.set_value = true;
    note.value = Some("secret-value".to_owned());
    let mut root = element(1, Role::Window, "Sign in to mail");
    root.children = vec![password, sign_in, note];
    let mut mail = window(103, "mail", "Sign in to mail");
    mail.focused = true;
    let mut platform = FakePlatform::new();
    platform.set_window(mail, root);
    platform
}

#[test]
fn a_run_appends_its_records_with_no_text_of_the_screen_the_model_or_the_lines() {
    let log = Log::new("secrets");
    let config = format!("[timing]\nlog = true\nfile = '{}'\n", log.name());
    let script = "I type secret-model-words.\nset #4 \"secret-typed\"\nclick #3\n---\n\
                  done \"secret-reason\"\n";
    let mut platform = with_password();
    let ran = run_with("timing-secrets", &config, script, &[], &mut platform);
    assert!(ran.done());

    let text = fs::read_to_string(&log.0).expect("the log is beside the config file");
    for secret in ["secret", "Ana", "Sign in", "Password", "#4", "mail"] {
        assert!(!text.contains(secret), "{secret}: {text}");
    }
    let records = log.records();
    let kinds: Vec<&Value> = records.iter().map(|record| &record["record"]).collect();
    assert_eq!(kinds, ["start", "step", "step", "end"], "{text}");
    assert_eq!(records[0]["mode"], "dry-run");
    let (first, done, end) = (&records[1], &records[2], &records[3]);
    assert_eq!(first["commands"], json!(["set", "click"]));
    assert_eq!(first["ran"], 2);
    // The script is in this process, and a dry run looks for no change.
    assert!(first["transport_us"].is_null() && first["response_us"].is_null());
    assert!(first["dispatch_us"].is_u64() && first["inference_us"].is_u64());
    assert_eq!(
        (&done["took"], &done["check"]),
        (&json!("done"), &json!("same"))
    );
    assert!(done["dispatch_us"].is_null());
    assert_eq!((&end["state"], &end["steps"]), (&json!("done"), &json!(2)));
    assert!(end["last_look_us"].is_u64());
    assert!(
        records
            .iter()
            .all(|record| record["run"] == records[0]["run"])
    );

    // A second run appends to the same file.
    let mut platform = with_password();
    run_with("timing-secrets", &config, script, &[], &mut platform);
    assert_eq!(log.records().len(), 8);
}

#[test]
fn the_log_is_written_only_when_it_is_turned_on() {
    let log = Log::new("off");
    let config = format!("[timing]\nfile = '{}'\n", log.name());
    let mut platform = with_password();
    run_with("timing-off", &config, "fail \"no\"\n", &[], &mut platform);
    assert!(!log.0.exists());
}

#[test]
fn a_log_that_cannot_be_opened_stops_the_run_before_it_reads_a_screen() {
    // The temporary folder is a folder, so no file of that path opens.
    let folder = std::env::temp_dir();
    let config = format!("[timing]\nlog = true\nfile = '{}'\n", folder.display());
    let config_file = std::env::temp_dir().join(format!(
        "offhand-run-timing-{}-folder.toml",
        std::process::id()
    ));
    fs::write(&config_file, config).expect("the temporary folder takes a file");
    let script = config_file.with_extension("txt");
    fs::write(&script, "fail \"no\"\n").expect("the temporary folder takes a file");
    let (config_path, script_path) = (config_file.display(), script.display());
    let line = format!("run|task|--config|{config_path}|--script|{script_path}");
    let Ok(Cli::Run(args)) = parse(line.split('|').map(str::to_owned)) else {
        panic!("the arguments parse");
    };
    let mut asked = false;
    let result = run_on(&args, |_: &Config, _| {
        asked = true;
        Err::<&mut dyn Platform, _>(offhand_core::error::Error::new(ErrorCode::Io, "no"))
    });
    _ = (fs::remove_file(&config_file), fs::remove_file(&script));
    let error = result.err().expect("the log does not open");
    assert_eq!(error.code, ErrorCode::Io);
    assert!(error.message.contains("(timing.file)"), "{}", error.message);
    assert!(!asked, "the platform was asked for");
}

#[test]
fn the_log_ends_each_run_with_the_state_its_json_ends_with() {
    use offhand_core::brain::{End, ModelError};
    use offhand_core::config::Run;
    use offhand_core::desktop::Desktop;
    use offhand_core::modes::Mode;

    let none = String::new;
    for end in [
        End::Done(none()),
        End::Failed(none()),
        End::Steps,
        End::Time,
        End::NoProgress,
        End::NoCommand,
        End::NeedsConfirm(none()),
        End::Stopped,
        End::Paused,
        End::Model(ModelError::Final(none())),
        End::Model(ModelError::Transient(none())),
    ] {
        let logged = crate::step_log::state(&end);
        let outcome = Outcome {
            mode: Mode::DryRun,
            desktop: Desktop::Person,
            aside: None,
            task: none(),
            steps: Vec::new(),
            new_tasks: Vec::new(),
            end,
            bounds: Run::default(),
        };
        assert_eq!(outcome.to_json()["end"]["state"], logged);
    }
}
