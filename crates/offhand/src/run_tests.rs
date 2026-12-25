//! `offhand run`, against a scripted desktop, with scripts written here.

use std::fs;
use std::path::PathBuf;

use offhand_core::config::Config;
use offhand_core::desktop::{Desktop, Shown};
use offhand_core::error::{Error, ErrorCode};
use offhand_core::platform::fake::{FakePlatform, Received};
use offhand_core::platform::{ElementAction, ElementHandle, OpenTarget, Platform};
use serde_json::json;

use crate::agents_tests::shared_folder;
use crate::args::{Cli, parse};
use crate::run::{Outcome, Typed, run_on, run_watched};
use crate::test_desktop::{bare, desktop, window};

const TASK: &str = "open Ana's message";

/// A script in the temporary folder, removed when the test ends.
struct Script(PathBuf);

impl Script {
    fn new(test: &str, replies: &str) -> Self {
        let name = format!("offhand-run-{}-{test}.txt", std::process::id());
        let file = std::env::temp_dir().join(name);
        fs::write(&file, replies).expect("the temporary folder takes a file");
        Self(file)
    }
}

impl Drop for Script {
    fn drop(&mut self) {
        _ = fs::remove_file(&self.0);
    }
}

/// The arguments of `offhand run` with the task, `options`, and every
/// setting at its default.
fn args(options: &[&str]) -> crate::args::RunArgs {
    let config = format!("{}/tests/fixtures/empty.toml", env!("CARGO_MANIFEST_DIR"));
    let line = ["run", TASK, "--config", &config]
        .into_iter()
        .chain(options.iter().copied());
    match parse(line.map(str::to_owned)) {
        Ok(Cli::Run(args)) => args,
        other => panic!("expected run, not {other:?}"),
    }
}

/// Runs the task with the replies of `script` and `options` on `platform`,
/// and says which desktop the platform was asked for.
fn run(
    platform: &mut FakePlatform,
    script: &str,
    options: &[&str],
) -> (Result<Outcome, Error>, Option<Desktop>) {
    let script = Script::new(&format!("{:p}", &raw const *platform), script);
    let file = script.0.display().to_string();
    let mut asked = None;
    let args = args(&[&["--script", &file], options].concat());
    let outcome = run_on(&args, |_: &Config, desktop| {
        asked = Some(desktop);
        Ok(platform as &mut dyn Platform)
    });
    (outcome, asked)
}

fn press(handle: u64) -> Received {
    Received::Action(ElementHandle(handle), ElementAction::Press)
}

#[test]
fn a_run_without_a_place_in_the_list_of_agents_does_not_act() {
    // A file where this test's own list should be.
    let list = shared_folder().unwrap().join("agents");
    fs::write(&list, "").unwrap();
    let options = ["--mode", "background", "--app", "mail"];
    let script = "click #7\n---\ndone \"it is open\"\n";
    let mut platform = desktop();
    let text = run(&mut platform, script, &options).0.unwrap().to_text();
    assert!(text.contains("not in the list of agents"), "{text}");
    assert!(platform.received().is_empty());
    fs::remove_file(list).unwrap();
    run(&mut platform, script, &options).0.unwrap();
    assert_eq!(platform.received(), [press(7)]);
}

const OWN: [&str; 4] = ["--mode", "background", "--desktop", "own"];

#[test]
fn a_dry_run_shows_each_step_and_does_nothing() {
    let mut platform = desktop();
    let script = "I open the message.\nclick #7\n---\ndone \"the message is open\"\n";
    let (ran, asked) = run(&mut platform, script, &[]);
    let ran = ran.unwrap();
    // It read the window that has the keyboard, on the person's desktop.
    assert_eq!(asked, Some(Desktop::Person));
    assert!(platform.received().is_empty());
    assert!(ran.done());
    let said = "dry-run on the person's desktop: task \"open Ana's message\"\n\
                step 1: the model said \"I open the message.\\nclick #7\"\n  \
                click #7\n  \
                1 line passed every check; nothing was done\n\
                step 2: the model said \"done \\\"the message is open\\\"\"\n  \
                done: the message is open\n  \
                the window read the same on a fresh look\n\
                done in 2 steps: the message is open\n";
    assert_eq!(ran.to_text(), said);
    let data = ran.to_json();
    assert_eq!(
        (&data["mode"], &data["desktop"]),
        (&json!("dry-run"), &json!("person"))
    );
    assert_eq!(data["task"], TASK);
    let screen = json!({ "state": "not_looked", "looks": 0, "error": null });
    let first = json!({
        "said": "I open the message.\nclick #7",
        "took": "lines",
        "lines": ["click #7"],
        "done": 1,
        "stopped": null,
        "dropped": 0,
        "screen": screen,
    });
    assert_eq!(data["steps"][0], first);
    let last = json!({
        "said": "done \"the message is open\"",
        "took": "done",
        "reason": "the message is open",
        "agreed": true,
        "look": "same",
    });
    assert_eq!(data["steps"][1], last);
    let end = json!({ "state": "done", "message": "done in 2 steps: the message is open" });
    assert_eq!(data["end"], end);
}

#[test]
fn on_the_agents_own_desktop_the_model_opens_the_app_and_the_run_takes_its_window() {
    // The scripted desktop stands for the agent's own: one window, which
    // is the app's.
    let mut platform = FakePlatform::new();
    platform.set_installed(&["Mail"]);
    let tree = desktop().snapshot(offhand_core::platform::WindowHandle(103));
    platform.set_window(window(103, "mail", "Inbox"), tree.unwrap());
    let script = "open \"Mail\"\nwait 1\n---\nclick #7\n---\ndone \"opened\"\n";
    let (ran, asked) = run(&mut platform, script, &OWN);
    let ran = ran.unwrap();

    assert_eq!(asked, Some(Desktop::Own), "the platform is made for it");
    assert_eq!(platform.opened(), [OpenTarget::App("Mail".to_owned())]);
    assert_eq!(platform.received(), [press(7)]);
    let text = ran.to_text();
    assert!(text.starts_with("background on the agent's own desktop: task "));
    assert!(
        text.contains("  open \"Mail\"\n  wait 1\n  ran 2 lines\n"),
        "{text}"
    );
    assert!(text.ends_with("done in 3 steps: opened\n"), "{text}");
}

#[test]
fn among_several_windows_there_the_one_named_is_taken_and_with_no_name_none() {
    let script = "open \"Mail\"\n---\nclick #7\n---\nfail \"no window\"\n";
    let mut platform = desktop();
    platform.set_installed(&["Mail"]);
    let (ran, _) = run(
        &mut platform,
        script,
        &[&OWN[..], &["--app", "MAIL"]].concat(),
    );
    assert_eq!(platform.received(), [press(7)]);
    assert_eq!(ran.unwrap().to_json()["steps"][1]["done"], 1);

    let mut platform = desktop();
    platform.set_installed(&["Mail"]);
    let (ran, _) = run(&mut platform, script, &OWN);
    // The click named an element of no window: the session never had one.
    assert!(platform.received().is_empty());
    let data = ran.unwrap().to_json();
    assert_eq!(data["steps"][1]["error"]["code"], "stale_ref");
    assert_eq!(data["end"]["state"], "failed");
}

#[test]
fn a_real_mode_on_the_persons_desktop_runs_on_the_window_named() {
    let mut platform = desktop();
    let script = "click #7\n---\ndone \"opened\"\n";
    let options = ["--mode", "background", "--title", "inbox"];
    let (ran, asked) = run(&mut platform, script, &options);
    assert_eq!(asked, Some(Desktop::Person));
    assert_eq!(platform.received(), [press(7)]);
    let text = ran.unwrap().to_text();
    assert!(
        text.contains("  ran 1 line\n  no screen change seen in 3 looks\n"),
        "{text}"
    );
}

#[test]
fn a_line_the_person_does_not_approve_ends_the_run_with_what_was_asked() {
    let mut platform = desktop();
    // `#2` is the Send button, and nobody sits at the scripted desktop.
    let script = "click #7\nclick #2\nclick #7\n---\nclick #2\n";
    let (ran, _) = run(
        &mut platform,
        script,
        &["--mode", "background", "--app", "mail"],
    );
    let ran = ran.unwrap();
    assert!(!ran.done());
    assert_eq!(
        (platform.received(), platform.asked().len()),
        (&[press(7)][..], 1)
    );
    let text = ran.to_text();
    let stopped = "  ran 1 line\n  line 2 stopped the batch: needs_confirm: Nobody at the \
                   machine answered within 30000 ms. The line was stopped for: \"Send\" matches \
                   the risk word `send`. Tell the person, and do not try to reach the same end another way.\n  \
                   dropped 1 line\n";
    assert!(text.contains(stopped), "{text}");
    let end = "stopped: a line waits for a yes from the person at the machine and did not get \
               it, and a run does not ask twice: Nobody at the machine answered within 30000 \
               ms. The line was stopped for: \"Send\" matches the risk word `send`. Tell the person, and do not try to reach the same end another way.\n";
    assert!(text.ends_with(end), "{text}");
    let data = ran.to_json();
    assert_eq!(data["end"]["state"], "needs_confirm");
    assert_eq!(data["steps"][0]["stopped"]["code"], "needs_confirm");
    assert_eq!(data["steps"][0]["stopped"]["line"], 2);
    assert_eq!(data["steps"].as_array().map(Vec::len), Some(1));
}

#[test]
fn a_script_that_runs_out_ends_the_run_and_says_so() {
    let mut platform = desktop();
    let (ran, _) = run(&mut platform, "click #7\n", &[]);
    let ran = ran.unwrap();
    assert!(!ran.done());
    let end = "stopped: the model gave no reply: the script ran out: it held 1 reply, and the \
               task was not ended by then\n";
    assert!(ran.to_text().ends_with(end));
    assert_eq!(ran.to_json()["end"]["state"], "model");
}

#[test]
fn without_a_script_no_model_is_set_up_and_nothing_is_read() {
    let refused = run_on(&args(&["--mode", "background"]), |_, _| {
        panic!("no platform is made for a run with no model")
    });
    let refused = refused.err().expect("a run with no model is refused");
    assert_eq!(refused.code, ErrorCode::Unsupported);
    assert!(refused.message.starts_with("no model is set up yet"));
    assert!(refused.message.contains("--script <file>"));
}

#[test]
fn a_window_choice_that_cannot_stand_is_refused_before_anything_is_read() {
    let script = Script::new("choice", "click #7\n");
    let file = script.0.display().to_string();
    for (options, said) in [
        (
            &["--mode", "background"][..],
            "name it with --window, --app or --title",
        ),
        (
            &["--mode", "drive"],
            "name it with --window, --app or --title",
        ),
        (
            &[
                "--mode",
                "background",
                "--desktop",
                "own",
                "--window",
                "103",
            ],
            "leave --window out",
        ),
        (
            &["--mode", "drive", "--desktop", "own"],
            "goes with background mode only",
        ),
    ] {
        let args = args(&[&["--script", &file], options].concat());
        let refused = run_on(&args, |_, _| panic!("no platform is made: {options:?}"));
        let refused = refused.err().expect("the options are refused");
        assert_eq!(refused.code, ErrorCode::InvalidArgs, "{options:?}");
        assert!(refused.message.contains(said), "{options:?}: {refused}");
    }
    // A window that is not there ends the run before its first step.
    let mut platform = desktop();
    let (refused, _) = run(&mut platform, "click #7\n", &["--app", "Solitaire"]);
    let refused = refused.err().expect("no such window");
    assert_eq!(refused.code, ErrorCode::InvalidArgs);
    // And so does a script that is not there.
    let args = args(&["--script", "no-such-folder/replies.txt"]);
    let refused = run_on(&args, |_, _| panic!("no platform is made"));
    let refused = refused.err().expect("no such file");
    assert_eq!(refused.code, ErrorCode::Io);
    assert!(refused.message.contains("no-such-folder"), "{refused}");
}

#[test]
fn a_run_the_person_was_not_shown_says_so_and_ends_by_its_task() {
    let script = Script::new("watched", "done \"nothing to do\"\n");
    let file = script.0.display().to_string();
    let mut platform = FakePlatform::new();
    platform.set_window(window(103, "mail", "Inbox"), bare("Inbox"));
    let args = args(&[&["--script", &file], &OWN[..]].concat());
    let failed = Some(Shown::Failed("no watch window on this machine".to_owned()));
    let (printed, done) = run_watched(&args, None, &Typed::nothing(), |_, _| {
        Ok((Box::new(platform), failed))
    });
    let (text, data) = printed.unwrap();
    assert!(done);
    let last = "done in 1 step: nothing to do\nthe person is not shown this desktop: no watch \
                window on this machine\n";
    assert!(text.ends_with(last), "{text}");
    assert_eq!(data["end"]["state"], "done");
    assert!(data["watch"].is_string());
}
