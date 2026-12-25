use std::path::PathBuf;

use offhand_core::desktop::Desktop;
use offhand_core::error::ErrorCode;
use offhand_core::modes::Mode;
use offhand_core::platform::WindowHandle;

use crate::args::{Cli, Pick, RunArgs, parse};

fn run(options: &[&str]) -> Result<RunArgs, (ErrorCode, String)> {
    let line = ["run"].iter().chain(options).map(|arg| (*arg).to_owned());
    match parse(line) {
        Ok(Cli::Run(parsed)) => Ok(parsed),
        Ok(other) => panic!("expected run, not {other:?}"),
        Err(error) => Err((error.code, error.message)),
    }
}

#[test]
fn run_reads_the_task_and_its_options_in_any_order() {
    let parsed = run(&[
        "--script",
        "demo.txt",
        "--mode",
        "background",
        "choose a character",
        "--desktop",
        "own",
        "--json",
        "--config",
        "c.toml",
        "--app",
        "Character Map",
    ]);
    let expected = RunArgs {
        task: "choose a character".to_owned(),
        script: Some(PathBuf::from("demo.txt")),
        mode: Some(Mode::Background),
        desktop: Some(Desktop::Own),
        pick: Pick::App("Character Map".to_owned()),
        config: Some(PathBuf::from("c.toml")),
        json: true,
        json_lines: false,
    };
    assert_eq!(parsed, Ok(expected));
    // With the task alone, nothing else is chosen: a dry run, and no model.
    let bare = run(&["tidy up"]).unwrap();
    assert_eq!((bare.script, bare.mode, bare.desktop), (None, None, None));
    assert_eq!(bare.pick, Pick::Keyboard);
    let picked = |options: &[&str]| run(&[&["x"], options].concat()).map(|run| run.pick);
    assert_eq!(
        picked(&["--window", "7"]),
        Ok(Pick::Handle(WindowHandle(7)))
    );
    assert_eq!(
        picked(&["--title", "Draft"]),
        Ok(Pick::Title("Draft".to_owned()))
    );
}

#[test]
fn run_needs_one_task_and_knows_its_options() {
    let said = |options: &[&str]| run(options).unwrap_err();
    let needs = "run needs a task: offhand run \"what to do\" --script <file>";
    for none in [&[][..], &["--script", "demo.txt"], &["  "]] {
        assert_eq!(said(none), (ErrorCode::InvalidArgs, needs.to_owned()));
    }
    let two = said(&["open", "Notepad"]);
    assert_eq!(two.1, "give the task as one argument, in quotes");
    for (options, message) in [
        (
            &["x", "--snapshot", "0a"][..],
            "unknown option `--snapshot`",
        ),
        (&["x", "--stdin"], "unknown option `--stdin`"),
        (&["x", "--script"], "--script needs a value"),
        (
            &["x", "--json", "--json-lines"],
            "give --json, one result at the end, or --json-lines, one line for each step",
        ),
        (
            &["x", "--mode", "turbo"],
            "unknown mode `turbo`; use dry-run, background, auto, drive or guide",
        ),
        (
            &["x", "--app", "a", "--title", "b"],
            "give at most one of --window, --app and --title",
        ),
    ] {
        assert_eq!(said(options), (ErrorCode::InvalidArgs, message.to_owned()));
    }
    assert_eq!(
        parse(["run", "x", "-h"].map(str::to_owned).into_iter()),
        Ok(Cli::Help)
    );
}
