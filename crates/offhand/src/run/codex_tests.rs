//! Codex as the harness: how its program is found, what it is started
//! with, and that the longest rules a config file allows start it. No test
//! asks a real Codex (`codex_stream_tests` has what is read of one).

use std::ffi::OsStr;
use std::fs;
use std::path::Path;
use std::process::Command;

use offhand_core::brain::{ModelError, Turn};
use offhand_core::config::{self, Config, HarnessName};
use offhand_core::platform::Platform;
use serde_json::Value;

use super::codex::{command, quoted, reply};
use super::config_tests::Temporary;
use super::harness::{Harness, Started, find};
use super::harness_tests::{Folder, PATIENCE};
use super::notes_tests;
use super::run_asked;
use crate::args::{Cli, parse};
use crate::step_log;
use crate::test_desktop::desktop;

pub(super) const TURN: Turn<'static> = Turn {
    instructions: "RULES",
    task: "TASK-WORDS",
    earlier: "",
    answer: "ANSWER-WORDS",
    screen: "#1 field \"Name\"=\"SCREEN-WORDS\"\n",
    picture: None,
};

#[test]
fn codex_is_given_the_rules_as_an_argument_and_nothing_else_of_the_turn() {
    let args = |command: &Command| -> Vec<String> {
        let args = command.get_args().map(OsStr::to_string_lossy);
        args.map(|arg| arg.into_owned()).collect()
    };
    let fixed = [
        "exec",
        "--json",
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
        "skills.bundled.enabled=false",
        "-c",
        "project_root_markers=[]",
        "-c",
        "tools.experimental_request_user_input.enabled=false",
        "-c",
        "include_environment_context=false",
        "-c",
        "include_permissions_instructions=false",
        "-c",
        "history.persistence=\"none\"",
    ];
    // The rules end with words for Codex alone: that it has no tools.
    let rules = [
        "-c",
        "instructions=\"RULES\\n\\nYou have no tools here. The tools named `exec` and `wait` \
         answer every call with an error and run nothing: never call them. Your whole answer \
         is the text of your reply.\"",
    ];
    let (program, folder) = (Path::new("/bin/codex"), Path::new("/tmp/made/for-it"));
    let asked = command(program, "gpt-6-luna", TURN.instructions, folder);
    let named = [&fixed[..], &["--model", "gpt-6-luna"], &rules].concat();
    assert_eq!(args(&asked), named);
    assert_eq!(asked.get_program(), "/bin/codex");
    // It starts in the folder made for it, and Git is told to look for a
    // repository no higher: the one variable it is given beside offhand's.
    assert_eq!(asked.get_current_dir(), Some(folder));
    let ceiling = (
        OsStr::new("GIT_CEILING_DIRECTORIES"),
        Some(OsStr::new("/tmp/made")),
    );
    assert_eq!(asked.get_envs().collect::<Vec<_>>(), [ceiling]);
    // With no model named, the harness is asked for none.
    let unnamed = command(program, "", TURN.instructions, folder);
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
    let asked = command(Path::new("codex"), "", more, Path::new("made"));
    let last = asked.get_args().last().map(OsStr::to_string_lossy);
    let last = last.expect("the rules are the last argument");
    let inside =
        "instructions=\"x\\\"\\nsandbox_mode=\\\"danger-full-access\\n\\nYou have no tools";
    assert!(last.starts_with(inside), "{last}");
    assert!(last.ends_with("the text of your reply.\""), "{last}");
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
fn a_program_of_codex_that_is_not_there_gives_no_reply_and_leaves_no_folder() {
    let folder = Folder::new("codex-gone");
    let gone = folder.0.join("codex.exe");
    let error = reply(&gone, "", "RULES", "anything", PATIENCE, &mut || false);
    let error = error.expect_err("no program");
    assert!(
        matches!(&error, ModelError::Final(why) if why.starts_with("the harness did not start: ")),
        "{error:?}"
    );
    // The folder made for it went with it.
    let own = format!("offhand-codex-{}-", std::process::id());
    let left = fs::read_dir(std::env::temp_dir()).expect("the temporary folder is read");
    let left = left.filter_map(|entry| entry.ok()?.file_name().into_string().ok());
    assert_eq!(left.filter(|name| name.starts_with(&own)).count(), 0);
}

/// The rules a run on the agent's own desktop shows its model when the
/// config file holds the longest notes it may, each character a quote,
/// which takes the most room in an argument: four characters on Windows.
fn longest_rules(test: &str) -> String {
    let quotes = |most: usize| "\"".repeat(most);
    let config = format!(
        "[run]\ninstructions = '{}'\n\n[run.app_notes]\nmail = '{}'\n",
        quotes(4000),
        quotes(2000)
    );
    let mut platform = desktop();
    platform.set_installed(&["Mail"]);
    let options = ["--mode", "background", "--desktop", "own", "--app", "mail"];
    let script = "I open it.\nclick #7\n---\ndone \"opened\"\n";
    let ran = notes_tests::run(test, &config, script, &options, &mut platform);
    let rules = ran.shown.into_iter().max_by_key(String::len);
    let rules = rules.expect("the run had a turn");
    assert!(rules.matches('"').count() >= 6000, "{}", rules.len());
    // The key of the app's note may hold 200 characters, and `mail` is 4.
    rules + &quotes(196)
}

#[test]
fn the_longest_rules_and_notes_a_config_may_hold_start_codex() {
    let folder = Folder::new("codex-longest");
    let rules = longest_rules("codex-longest");
    // This test program in the place of Codex: what starts it is Codex's
    // whole command line, with the longest name a model may have. The
    // rules are padded for a program whose path is as long as Windows
    // lets a path be without asking, 260 characters.
    let program = std::env::current_exe().expect("this program");
    let room = 260_usize.saturating_sub(program.as_os_str().len());
    let rules = rules + &"x".repeat(room);
    let asked = command(&program, &"m".repeat(200), &rules, &folder.0);
    Started::new(asked).expect("a command line that long starts a program");
}

#[cfg(windows)]
#[test]
fn rules_too_long_for_a_command_line_say_so() {
    let folder = Folder::new("codex-too-long");
    let program = std::env::current_exe().expect("this program");
    let rules = longest_rules("codex-too-long") + &"\"".repeat(1000);
    let error = Started::new(command(&program, "", &rules, &folder.0)).expect_err("too long");
    assert!(
        matches!(&error, ModelError::Final(why) if why.contains("longer than the 32,767 characters")
            && why.contains("run.app_notes")),
        "{error:?}"
    );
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
