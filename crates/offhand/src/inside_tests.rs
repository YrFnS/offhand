//! A session inside a program, on a scripted window.

use offhand_core::config::Config;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::modes::Mode;
use offhand_core::platform::Platform;
use offhand_core::platform::fake::FakePlatform;
use serde_json::json;

use crate::inside::{Session, Settings};
use crate::mcp::holder::Holder;
use crate::mcp::protocol;
use crate::test_desktop::desktop;

fn session(mode: Mode) -> Session {
    Session::over("test", Config::default(), move |config, input, output| {
        let mut platform: FakePlatform = desktop();
        let mut holder = Holder::new(mode, &config)?;
        let platform: &mut dyn Platform = &mut platform;
        protocol::serve(input, output, Ok(platform), &mut holder)
            .map_err(|error| Error::new(ErrorCode::Io, error.to_string()))
    })
    .expect("a session")
}

#[test]
fn it_reads_a_window_and_runs_a_line_under_the_rules_of_a_server() {
    let mut session = session(Mode::Background);
    let read = session.text("observe", json!({})).expect("an answer");
    assert!(read.done, "{read:?}");
    assert!(read.text.starts_with("snapshot 1"), "{read:?}");
    let line = |line: &str| json!({ "snapshot": 1, "commands": line });
    let ran = session.text("act", line("wait 1")).expect("an answer");
    assert!(ran.done && ran.text.starts_with("ran 1 line"), "{ran:?}");
    // Nobody but the person can approve a line, the program that has offhand
    // in it included.
    let risky = session.text("act", line("key alt+f4")).expect("an answer");
    assert!(!risky.done, "{risky:?}");
}

#[test]
fn a_call_that_is_none_leaves_the_session_as_it_was() {
    let mut session = session(Mode::DryRun);
    let unknown = session.text("fly", json!({})).expect_err("no such tool");
    assert_eq!(unknown.code, ErrorCode::InvalidArgs);
    let status = session.text("status", json!({})).expect("an answer");
    assert!(status.text.starts_with("mode dry-run"), "{status:?}");
}

#[test]
fn a_server_that_is_over_says_why() {
    let gone = Session::over("test", Config::default(), |_, _, _| {
        Err(Error::new(ErrorCode::Unsupported, "no such desktop"))
    });
    let error = gone.map(|_| ()).expect_err("no session");
    assert_eq!(error.message, "no such desktop");
    let broken = Session::over("test", Config::default(), |_, _, _| panic!("a test's"));
    let error = broken.map(|_| ()).expect_err("no session");
    assert_eq!(error.message, "the session broke down");
}

#[test]
fn a_config_file_that_is_not_there_opens_nothing() {
    let settings = Settings {
        config: Some("no-such-folder/offhand.toml".into()),
        ..Settings::default()
    };
    let error = Session::open(settings).map(|_| ()).expect_err("no session");
    assert!(error.message.contains("no-such-folder"), "{error:?}");
}
