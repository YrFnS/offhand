//! Codex as the harness: how its program is found, what it is started
//! with, and what each way it can fail comes to. The program these tests
//! start is the stand-in of `harness_tests`, so no test asks a real Codex.

use std::ffi::OsStr;
use std::fs;
use std::path::Path;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use offhand_core::brain::{Model, ModelError, Turn};
use offhand_core::config::{self, Config, HarnessName};
use offhand_core::platform::Platform;
use serde_json::Value;

use super::codex::{command, quoted};
use super::config_tests::Temporary;
use super::harness::{Harness, find};
use super::harness_tests::{BEAT, Folder, PATIENCE, silent, stand_in};
use super::run_asked;
use crate::args::{Cli, parse};
use crate::step_log;
use crate::test_desktop::desktop;

const TURN: Turn<'static> = Turn {
    instructions: "RULES",
    task: "TASK-WORDS",
    earlier: "",
    answer: "ANSWER-WORDS",
    screen: "#1 field \"Name\"=\"SCREEN-WORDS\"\n",
};

/// The stand-in as a harness's program: it does what `does`, which comes
/// in the place of the model's name, says, and one that waits writes to
/// the file `beat`, which comes in the place of the program's path.
fn stood_in(beat: &Path, does: &str, _: &str) -> Command {
    let mut command = stand_in(does);
    command.env(BEAT, beat);
    command
}

/// A program that ends well and prints nothing, as a harness's program.
fn quiet(_: &Path, _: &str, _: &str) -> Command {
    silent()
}

/// The reply of a harness that starts no program ahead, as one for Codex
/// does, whose program is the stand-in doing `does`.
fn reply(does: &str, beat: &Path, wait: Duration) -> Result<String, ModelError> {
    Harness::started_by(stood_in, beat, does, wait).reply(&TURN, &mut || false)
}

#[test]
fn codex_is_given_the_rules_as_an_argument_and_nothing_else_of_the_turn() {
    let args = |command: &Command| -> Vec<String> {
        let args = command.get_args().map(OsStr::to_string_lossy);
        args.map(|arg| arg.into_owned()).collect()
    };
    let fixed = [
        "exec",
        "--ignore-user-config",
        "--ignore-rules",
        "--ephemeral",
        "--skip-git-repo-check",
        "--strict-config",
        "--no-subagents",
        "--sandbox",
        "read-only",
        "--color",
        "never",
        "--disable",
        "shell_tool",
        "--disable",
        "unified_exec",
        "--disable",
        "code_mode_host",
        "--disable",
        "view_image",
        "--disable",
        "sleep_tool",
        "--disable",
        "multi_agent",
        "--disable",
        "apps",
        "--disable",
        "plugins",
        "--disable",
        "hooks",
        "--disable",
        "goals",
        "--disable",
        "image_generation",
        "--disable",
        "computer_use",
        "--disable",
        "browser_use",
        "--disable",
        "tool_suggest",
        "--disable",
        "skill_mcp_dependency_install",
        "-c",
        "approval_policy=\"never\"",
        "-c",
        "web_search=\"disabled\"",
        "-c",
        "project_doc_max_bytes=0",
        "-c",
        "skills.include_instructions=false",
        "-c",
        "tools.experimental_request_user_input.enabled=false",
        "-c",
        "include_environment_context=false",
        "-c",
        "include_permissions_instructions=false",
        "-c",
        "history.persistence=\"none\"",
    ];
    let rules = ["-c", "instructions=\"RULES\""];
    let asked = command(Path::new("/bin/codex"), "gpt-6-luna", TURN.instructions);
    let named = [&fixed[..], &["--model", "gpt-6-luna"], &rules].concat();
    assert_eq!(args(&asked), named);
    assert_eq!(asked.get_program(), "/bin/codex");
    // It starts in a folder of offhand's own, which is there and is not
    // the folder offhand was started in.
    let own = std::env::temp_dir().join("offhand-codex");
    assert_eq!(asked.get_current_dir(), Some(own.as_path()));
    assert!(own.is_dir());
    // With no model named, the harness is asked for none.
    let unnamed = command(Path::new("/bin/codex"), "", TURN.instructions);
    assert_eq!(args(&unnamed), [&fixed[..], &rules].concat());

    // The task, the last answer and the screen are in what the harness
    // writes to standard input, and in no argument.
    let said = TURN.message();
    for words in ["TASK-WORDS", "ANSWER-WORDS", "SCREEN-WORDS"] {
        assert!(said.contains(words), "{words}");
        assert!(args(&asked).iter().all(|arg| !arg.contains(words)));
    }
}

#[test]
fn the_rules_are_one_string_of_toml_whatever_they_hold() {
    // A quote, a backslash, a line break and a tab are escaped, and so are
    // the characters TOML takes only escaped; letters beyond ASCII are
    // written as they are.
    let rules = "Say \"done\".\nA path: C:\\Users\ta\u{1b}b\u{7f}c žluťoučký";
    let written = "\"Say \\\"done\\\".\\nA path: C:\\\\Users\\ta\\u001bb\\u007Fc žluťoučký\"";
    assert_eq!(quoted(rules), written);
    // Rules that read as a setting of their own stay inside the string.
    let more = "x\"\nsandbox_mode=\"danger-full-access";
    let asked = command(Path::new("codex"), "", more);
    let last = asked.get_args().last().map(OsStr::to_string_lossy);
    assert_eq!(
        last.as_deref(),
        Some("instructions=\"x\\\"\\nsandbox_mode=\\\"danger-full-access\"")
    );
}

#[test]
fn codex_is_found_as_a_program_and_a_script_of_its_name_is_not_started() {
    let [scripts, programs] = ["codex-scripts", "codex-programs"].map(Folder::new);
    if cfg!(windows) {
        // The files an install through npm leaves: none is a program.
        for script in ["codex.cmd", "codex.bat", "codex.ps1", "codex"] {
            scripts.file(script);
            let refused = find("codex", Some(scripts.0.as_os_str())).expect_err(script);
            assert!(refused.contains("the harness `codex`"), "{refused}");
        }
        let program = programs.file("codex.exe");
        let path = std::env::join_paths([&scripts.0, &programs.0]).expect("a PATH");
        assert_eq!(find("codex", Some(&path)), Ok(program));
    } else {
        let program = programs.file("codex");
        let path = std::env::join_paths([&scripts.0, &programs.0]).expect("a PATH");
        assert_eq!(find("codex", Some(&path)), Ok(program));
    }
    let missing = find("codex", Some(Folder::new("codex-none").0.as_os_str()));
    let missing = missing.expect_err("no folder holds it");
    assert!(missing.contains("is not installed"), "{missing}");
}

#[test]
fn the_turn_reaches_standard_input_whole_and_what_is_printed_is_the_reply() {
    let reply = reply("echo", Path::new("unused"), PATIENCE).expect("a reply");
    // A reply is read without the blank at its end.
    let heard = format!("heard: {}", TURN.message().trim_end());
    assert!(reply.ends_with(&heard), "{reply}");
}

#[test]
fn a_program_that_fails_gives_no_reply() {
    let folder = Folder::new("codex-fails");
    let bad = reply("exit", Path::new("unused"), PATIENCE).expect_err("exit code 3");
    assert!(
        matches!(&bad, ModelError::Final(why) if why.contains("with exit code 3")),
        "{bad:?}"
    );
    let much = reply("much", Path::new("unused"), PATIENCE).expect_err("too much");
    assert!(
        matches!(&much, ModelError::Final(why) if why.contains("more than the 1048576 bytes")),
        "{much:?}"
    );
    let mut none = Harness::started_by(quiet, Path::new("unused"), "", PATIENCE);
    let nothing = "the harness ended well and printed no reply".to_owned();
    assert_eq!(
        none.reply(&TURN, &mut || false),
        Err(ModelError::Transient(nothing))
    );
    // Codex's own command line, for a program that is not there.
    let gone = folder.0.join("codex.exe");
    let mut gone = Harness::started_by(command, &gone, "", PATIENCE);
    let error = gone.reply(&TURN, &mut || false).expect_err("no program");
    assert!(
        matches!(&error, ModelError::Final(why) if why.starts_with("the harness did not start: ")),
        "{error:?}"
    );
}

#[test]
fn a_program_that_gives_no_reply_in_time_or_is_stopped_is_ended_and_gone() {
    let folder = Folder::new("codex-waits");
    for stop in [false, true] {
        let beat = folder.0.join(if stop { "stopped" } else { "late" });
        let beats = || fs::read(&beat).map_or(0, |beats| beats.len());
        let started = Instant::now();
        let error = if stop {
            // The person's stop is seen once the program runs.
            let mut asked = Harness::started_by(stood_in, &beat, "wait", PATIENCE * 10);
            asked.reply(&TURN, &mut || beats() > 0)
        } else {
            reply("wait", &beat, Duration::from_secs(2))
        };
        let wanted = if stop {
            let said =
                "the person stopped the session while the harness was asked, and it was ended";
            ModelError::Final(said.to_owned())
        } else {
            let said = "the harness gave no reply in 2000 ms (harness.reply_millis), and was ended";
            ModelError::Transient(said.to_owned())
        };
        assert_eq!(error, Err(wanted));
        assert!(started.elapsed() < PATIENCE);
        // It ran, and it writes no more.
        let before = beats();
        thread::sleep(Duration::from_millis(300));
        assert!(before > 0, "the stand-in never ran");
        assert_eq!(beats(), before);
    }
}

#[test]
fn a_run_asks_codex_when_the_config_names_it_and_starts_none_ahead() {
    let named = "[harness]\nname = \"codex\"\n";
    let settings = Config::from_toml(named).expect("a valid config").harness;
    assert!(settings.standby);
    // `harness.standby` is on, and no program of Codex waits for a turn;
    // one of Claude Code does.
    let asked = Harness::new(&settings, None);
    assert!(format!("{asked:?}").contains("standby: None"), "{asked:?}");
    let claude = config::Harness {
        name: HarnessName::Claude,
        ..settings
    };
    let ahead = Harness::new(&claude, None);
    assert!(format!("{ahead:?}").contains("standby: Some"), "{ahead:?}");
    // The harness has its word in the timing log.
    assert!(step_log::MODELS.contains(&HarnessName::Codex.word()));

    let folder = Folder::new("codex-run");
    let log = "offhand-run-codex-run.jsonl";
    let config = format!("{named}[timing]\nlog = true\nfile = '{log}'\n");
    let config = Temporary::new("codex-run.toml", &config);
    let log = std::env::temp_dir().join(log);
    _ = fs::remove_file(&log);
    let line = ["run", "tidy up", "--config", &config.path()].map(str::to_owned);
    let Ok(Cli::Run(args)) = parse(line.into_iter()) else {
        panic!("the arguments of run parse");
    };
    // No folder of this PATH holds Codex, so the run reaches the harness
    // and no real one is asked.
    let mut platform = desktop();
    let scripted = |_: &str| -> offhand_core::brain::Scripted { panic!("no script is read") };
    let path = Some(folder.0.as_os_str());
    let ran = run_asked(&args, None, scripted, path, |_: &Config, _| {
        Ok(&mut platform as &mut dyn Platform)
    });
    let data = ran.expect("the run starts").to_json();
    let logged = fs::read_to_string(&log).expect("the log was written");
    _ = fs::remove_file(&log);

    assert_eq!(data["end"]["state"], "model");
    let why = data["end"]["message"].as_str().unwrap_or_default();
    assert!(
        why.contains("the harness `codex` (harness.name) is not installed"),
        "{why}"
    );
    let start: Value = serde_json::from_str(logged.lines().next().unwrap_or_default()).unwrap();
    assert_eq!(
        (&start["record"], &start["model"]),
        (&"start".into(), &"codex".into())
    );
}
