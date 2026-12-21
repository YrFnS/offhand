//! The person's harness as the model of a run: how its program is found
//! and started, what it is given where, and what each way it can fail
//! comes to. The program these tests start is this test program again,
//! which stands in for a harness (see `a_stand_in_for_the_harness`), so
//! no test asks a real one.

use std::ffi::OsStr;
use std::fs::{self, OpenOptions};
use std::io::{self, Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use offhand_core::brain::{Model, ModelError, Turn};
use offhand_core::config::{self, Config, HarnessName};
use offhand_core::platform::Platform;
use serde_json::Value;

use super::config_tests::{Temporary, run_with};
use super::harness::{Harness, REPLY_BYTES_MOST, ask, claude, find};
use super::{run_asked, run_streamed};
use crate::args::{Cli, parse};
use crate::step_log;
use crate::test_desktop::desktop;

/// The variable that tells the stand-in what to do.
const DOES: &str = "OFFHAND_TEST_HARNESS_DOES";

/// The variable that names the file a waiting stand-in writes to.
const BEAT: &str = "OFFHAND_TEST_HARNESS_BEAT";

const THIS: &str = "run::harness_tests::a_stand_in_for_the_harness";

/// Long enough for a program that answers at once on a busy machine.
const PATIENCE: Duration = Duration::from_secs(60);

/// A folder in the temporary folder, removed with all it holds when the
/// test ends.
struct Folder(PathBuf);

impl Folder {
    fn new(test: &str) -> Self {
        let name = format!("offhand-run-harness-{}-{test}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).expect("the temporary folder takes a folder");
        Self(folder)
    }

    /// An empty file of this folder.
    fn file(&self, name: &str) -> PathBuf {
        let file = self.0.join(name);
        fs::write(&file, "").expect("the folder takes a file");
        file
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        _ = fs::remove_dir_all(&self.0);
    }
}

/// This test program, started again to do `does` in place of a harness.
fn stand_in(does: &str) -> Command {
    let mut command = Command::new(std::env::current_exe().expect("this program"));
    command
        .args([THIS, "--exact", "--nocapture"])
        .env(DOES, does);
    command
}

/// A program that ends well and prints nothing.
fn silent() -> Command {
    if cfg!(windows) {
        let mut command = Command::new("cmd.exe");
        command.args(["/d", "/c", "exit", "0"]);
        command
    } else {
        Command::new("true")
    }
}

/// Run as a test it does nothing. Started by `stand_in` it is the harness:
/// it prints after the test runner's own first lines, which a reply may
/// hold as it may hold any talk, and ends before the runner prints more.
#[test]
fn a_stand_in_for_the_harness() {
    let Ok(does) = std::env::var(DOES) else {
        return;
    };
    let mut out = io::stdout();
    match does.as_str() {
        "echo" => {
            let mut heard = String::new();
            let read = io::stdin().read_to_string(&mut heard);
            read.expect("standard input is text");
            write!(out, "heard: {heard}").expect("it prints");
        }
        "exit" => {
            write!(out, "click #1").expect("it prints");
            out.flush().expect("it prints");
            std::process::exit(3);
        }
        "wait" => {
            let beat = std::env::var_os(BEAT).expect("a file to write to");
            loop {
                let file = OpenOptions::new().create(true).append(true).open(&beat);
                _ = file.and_then(|mut file| file.write_all(b"."));
                thread::sleep(Duration::from_millis(20));
            }
        }
        "much" => {
            // More than a reply may hold and than a pipe takes unread.
            let much = vec![b'x'; 2 * REPLY_BYTES_MOST];
            _ = out.write_all(&much);
        }
        other => panic!("the stand-in does not know `{other}`"),
    }
    out.flush().expect("it prints");
    std::process::exit(0);
}

#[test]
fn what_is_said_reaches_standard_input_whole_and_what_is_printed_is_the_reply() {
    // Longer than a pipe holds, with a line break, quotes and letters
    // beyond ASCII.
    let said = format!(
        "The window:\n#1 field \"Name\"=\"žluťoučký\"\n{}",
        "#2\n".repeat(60_000)
    ) + "end";
    let reply = ask(stand_in("echo"), &said, PATIENCE, &mut || false).expect("a reply");
    assert!(
        reply.ends_with(&format!("heard: {said}")),
        "{}",
        reply.len()
    );
}

#[test]
fn a_harness_that_ends_badly_or_prints_nothing_gives_no_reply() {
    let bad = ask(stand_in("exit"), "anything", PATIENCE, &mut || false).expect_err("exit code 3");
    assert!(
        matches!(&bad, ModelError::Final(why) if why.contains("with exit code 3")),
        "{bad:?}"
    );
    let none = ask(silent(), "anything", PATIENCE, &mut || false).expect_err("nothing printed");
    let nothing = "the harness ended well and printed no reply".to_owned();
    assert_eq!(none, ModelError::Transient(nothing));
}

#[test]
fn a_harness_that_gives_no_reply_in_time_is_ended_and_gone() {
    let folder = Folder::new("slow");
    let beat = folder.0.join("beat");
    let mut command = stand_in("wait");
    command.env(BEAT, &beat);
    let started = Instant::now();
    let late =
        ask(command, "anything", Duration::from_secs(2), &mut || false).expect_err("no reply");
    assert!(
        matches!(&late, ModelError::Transient(why) if why.contains("no reply in 2000 ms")),
        "{late:?}"
    );
    assert!(started.elapsed() < PATIENCE);
    // It ran, and it writes no more.
    let beats = || fs::read(&beat).map_or(0, |beats| beats.len());
    let before = beats();
    thread::sleep(Duration::from_millis(300));
    assert!(before > 0, "the stand-in never ran");
    assert_eq!(beats(), before);
}

/// A harness that never answers: the stand-in, asked as `Harness` asks its
/// program, with ten times `PATIENCE` to reply in. It looks at the stop
/// only once the stand-in runs, so the test knows that there was a program
/// to end.
struct Silent(PathBuf);

impl Silent {
    /// How much the stand-in has written to its file.
    fn beats(&self) -> usize {
        fs::read(&self.0).map_or(0, |beats| beats.len())
    }
}

impl Model for Silent {
    fn reply(
        &mut self,
        turn: &Turn<'_>,
        stopped: &mut dyn FnMut() -> bool,
    ) -> Result<String, ModelError> {
        let mut command = stand_in("wait");
        command.env(BEAT, &self.0);
        let mut stopped = || self.beats() > 0 && stopped();
        ask(command, &turn.message(), PATIENCE * 10, &mut stopped)
    }
}

#[test]
fn the_stop_key_ends_a_run_that_waits_for_a_reply_and_the_harness_is_gone() {
    let folder = Folder::new("stop");
    let config = Temporary::new("harness-stop.toml", "");
    let script = folder.file("script");
    let line = ["run", "tidy up", "--mode", "background", "--app", "mail"];
    let files = ["--config".to_owned(), config.path(), "--script".to_owned()];
    let line = line.map(str::to_owned).into_iter().chain(files);
    let line = line.chain([script.display().to_string()]);
    let Ok(Cli::Run(args)) = parse(line) else {
        panic!("the arguments of run parse");
    };
    // The first read of the window starts the watch on the stop key. The
    // model's first look at it sees no press, and its second sees two.
    let mut platform = desktop();
    let start = Instant::now();
    platform.press(&[]);
    platform.press(&[start, start + Duration::from_millis(300)]);
    let silent = Silent(folder.0.join("beat"));
    let beats = Silent(silent.0.clone());
    let ran = run_streamed(
        &args,
        None,
        |_: &str| silent,
        |_: &Config, _| Ok(&mut platform as &mut dyn Platform),
    );
    let data = ran.expect("the run starts").to_json();

    assert_eq!(data["end"]["state"], "stopped");
    assert_eq!(data["steps"].as_array().map(Vec::len), Some(0));
    // Well before the reply was given up on.
    assert!(start.elapsed() < PATIENCE);
    // The stand-in ran, and it writes no more.
    let before = beats.beats();
    thread::sleep(Duration::from_millis(300));
    assert!(before > 0, "the stand-in never ran");
    assert_eq!(beats.beats(), before);
}

#[test]
fn a_reply_over_the_most_bytes_ends_the_harness() {
    let started = Instant::now();
    let much = ask(stand_in("much"), "anything", PATIENCE, &mut || false).expect_err("too much");
    assert!(
        matches!(&much, ModelError::Final(why) if why.contains("more than the 1048576 bytes")),
        "{much:?}"
    );
    // The stand-in was still writing, and was not waited for.
    assert!(started.elapsed() < PATIENCE);
}

#[test]
fn a_program_that_is_not_there_does_not_start() {
    let folder = Folder::new("gone");
    let gone = Command::new(folder.0.join("no-such-harness"));
    let error = ask(gone, "anything", PATIENCE, &mut || false).expect_err("nothing to start");
    assert!(
        matches!(&error, ModelError::Final(why) if why.starts_with("the harness did not start: ")),
        "{error:?}"
    );
}

#[test]
fn the_program_is_found_by_its_whole_path_in_the_first_folder_that_holds_it() {
    let [empty, first, second] = ["empty", "first", "second"].map(Folder::new);
    let file = if cfg!(windows) {
        "claude.exe"
    } else {
        "claude"
    };
    let (program, _) = (first.file(file), second.file(file));
    let folders = [&empty.0, &first.0, &second.0];
    let path = std::env::join_paths(folders).expect("a PATH");
    assert_eq!(find("claude", Some(&path)), Ok(program.clone()));

    let nowhere = [empty.0.as_os_str(), OsStr::new("")];
    for path in [Some(nowhere[0]), Some(nowhere[1]), None] {
        let missing = find("claude", path).expect_err("no folder holds it");
        assert!(missing.contains("is not installed"), "{missing}");
        assert!(missing.contains(file), "{missing}");
    }
    if cfg!(windows) {
        // A script of that name is passed over for a program after it,
        // and alone it is refused by what it is.
        empty.file("claude.cmd");
        assert_eq!(find("claude", Some(&path)), Ok(program));
        let script = find("claude", Some(empty.0.as_os_str())).expect_err("a script");
        assert!(script.contains("a .cmd or .bat script only"), "{script}");
    } else {
        // A folder that is not written whole is passed over: the tests
        // start in the folder of the crate, which holds this file.
        let here = Path::new(env!("CARGO_MANIFEST_DIR"));
        assert!(find("Cargo.toml", Some(OsStr::new("."))).is_err());
        assert_eq!(
            find("Cargo.toml", Some(here.as_os_str())),
            Ok(here.join("Cargo.toml"))
        );
    }
}

#[test]
fn claude_is_given_the_rules_as_an_argument_and_nothing_else_of_the_turn() {
    let turn = Turn {
        instructions: "RULES",
        task: "TASK-WORDS",
        earlier: "",
        answer: "ANSWER-WORDS",
        screen: "#1 field \"Name\"=\"SCREEN-WORDS\"\n",
    };
    let command = claude(Path::new("/bin/claude"), "haiku", turn.instructions);
    let args = |command: &Command| -> Vec<String> {
        let args = command.get_args().map(OsStr::to_string_lossy);
        args.map(|arg| arg.into_owned()).collect()
    };
    let fixed = [
        "-p",
        "--output-format",
        "text",
        "--no-session-persistence",
        "--tools",
        "",
        "--strict-mcp-config",
        "--mcp-config",
        "{\"mcpServers\":{}}",
        "--setting-sources",
        "",
    ];
    let named = [
        &fixed[..],
        &["--model", "haiku", "--system-prompt", "RULES"],
    ]
    .concat();
    assert_eq!(args(&command), named);
    assert_eq!(command.get_program(), "/bin/claude");
    // With no model named, the harness is asked for none.
    let own = claude(Path::new("/bin/claude"), "", turn.instructions);
    assert_eq!(
        args(&own),
        [&fixed[..], &["--system-prompt", "RULES"]].concat()
    );

    // The task, the last answer and the screen are in what `ask` writes
    // to standard input, and in no argument.
    let said = turn.message();
    for words in ["TASK-WORDS", "ANSWER-WORDS", "SCREEN-WORDS"] {
        assert!(said.contains(words), "{words}");
        assert!(args(&command).iter().all(|arg| !arg.contains(words)));
    }
}

#[test]
fn no_harness_is_asked_unless_the_config_names_one_and_no_script_is() {
    assert!(Harness::new(&config::Harness::default(), None).is_none());
    // The harness has its word in the timing log.
    assert!(step_log::MODELS.contains(&HarnessName::Claude.word()));
    // A script on the command line is the model, whatever the config
    // names: its reply ended this run.
    let named = "[harness]\nname = \"claude\"\n";
    let mut platform = desktop();
    let ran = run_with("harness-script", named, "fail \"no\"\n", &[], &mut platform);
    assert_eq!(ran.to_json()["end"]["state"], "failed");
}

#[test]
fn a_run_with_no_script_asks_the_harness_the_config_names() {
    let folder = Folder::new("run");
    let log = "offhand-run-harness-run.jsonl";
    let config = format!("[harness]\nname = \"claude\"\n[timing]\nlog = true\nfile = '{log}'\n");
    let config = Temporary::new("harness-run.toml", &config);
    let log = std::env::temp_dir().join(log);
    _ = fs::remove_file(&log);
    let line = ["run", "tidy up", "--config", &config.path()].map(str::to_owned);
    let Ok(Cli::Run(args)) = parse(line.into_iter()) else {
        panic!("the arguments of run parse");
    };
    // No folder of this PATH holds the harness, so the run reaches it and
    // no real one is asked.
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
    assert_eq!(data["steps"].as_array().map(Vec::len), Some(0));
    let why = data["end"]["message"].as_str().unwrap_or_default();
    assert!(
        why.contains("the harness `claude` (harness.name) is not installed"),
        "{why}"
    );
    let start: Value = serde_json::from_str(logged.lines().next().unwrap_or_default()).unwrap();
    assert_eq!(
        (&start["record"], &start["model"]),
        (&"start".into(), &"claude".into())
    );
}
