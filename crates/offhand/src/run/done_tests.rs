//! `offhand run` takes no `done` of a window it could not read, and its
//! text never says that a look read what it did not.

use offhand_core::config::Config;
use offhand_core::platform::Platform;
use offhand_core::platform::fake::FakePlatform;

use super::{Outcome, run_on};
use crate::args::{Cli, parse};
use crate::test_desktop::desktop;

const OWN: [&str; 4] = ["--mode", "background", "--desktop", "own"];

/// Runs a task with the replies of `script` on the agent's own desktop,
/// which `platform` stands for.
fn run_own(platform: &mut FakePlatform, name: &str, script: &str) -> Outcome {
    let file = std::env::temp_dir().join(format!(
        "offhand-run-done-{}-{name}.txt",
        std::process::id()
    ));
    std::fs::write(&file, script).expect("the temporary folder takes a file");
    let config = format!("{}/tests/fixtures/empty.toml", env!("CARGO_MANIFEST_DIR"));
    let file_name = file.display().to_string();
    let line = [
        "run", "save it", "--config", &config, "--script", &file_name,
    ]
    .into_iter()
    .chain(OWN);
    let Ok(Cli::Run(args)) = parse(line.map(str::to_owned)) else {
        panic!("the arguments of run parse");
    };
    let outcome = run_on(&args, |_: &Config, _| Ok(platform as &mut dyn Platform));
    _ = std::fs::remove_file(&file);
    outcome.expect("the run starts")
}

/// The text claims no fresh look, and says once that `done` was not taken.
fn says_unread(text: &str) {
    assert!(!text.contains("read the same"), "{text}");
    assert!(!text.contains("read otherwise"), "{text}");
    assert!(
        text.contains("  the window could not be read, so `done` is not taken"),
        "{text}"
    );
}

#[test]
fn done_with_no_app_opened_on_the_agents_own_desktop_is_not_done() {
    // What the verifier ran: a script of one `done`, and no app opened.
    let mut platform = FakePlatform::new();
    let ran = run_own(&mut platform, "alone", "done \"all saved\"\n");
    assert!(!ran.done());
    says_unread(&ran.to_text());
    let data = ran.to_json();
    assert_eq!(data["steps"][0]["agreed"], false);
    assert_eq!(data["steps"][0]["look"], "unread");
    assert_eq!(data["end"]["state"], "model");
    assert!(platform.opened().is_empty() && platform.received().is_empty());
}

#[test]
fn done_among_two_windows_on_the_agents_own_desktop_is_not_done() {
    // The scripted desktop has three windows and the run names none, so it
    // takes no window and reads none.
    let mut platform = desktop();
    platform.set_installed(&["Mail"]);
    let script = "open \"Mail\"\n---\ndone \"opened\"\n---\nfail \"which window\"\n";
    let ran = run_own(&mut platform, "two", script);
    assert!(!ran.done());
    let text = ran.to_text();
    says_unread(&text);
    assert!(text.contains("  open \"Mail\"\n  ran 1 line\n"), "{text}");
    let data = ran.to_json();
    assert_eq!(data["steps"][1]["look"], "unread");
    assert_eq!(data["end"]["state"], "failed");
}
