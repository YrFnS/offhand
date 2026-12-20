//! The harness's program, started ahead of its turn: what it is started
//! with, what it is written and what is read of what it prints, which
//! program answers which turn, and that none outlives its run. The
//! program these tests start is this test program again, which stands in
//! for a harness (see `a_stand_in_for_a_harness_that_waits`), so no test
//! asks a real one.

use std::ffi::OsStr;
use std::fs::{self, OpenOptions};
use std::io::{self, Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use offhand_core::brain::{Model, ModelError, Turn};
use offhand_core::config::Config;
use offhand_core::platform::Platform;
use serde_json::Value;

use super::config_tests::Temporary;
use super::run_streamed;
use super::standby::{Standby, claude, line, reply_of};
use crate::args::{Cli, parse};
use crate::test_desktop::desktop;

/// The variable that tells the stand-in what to do.
const DOES: &str = "OFFHAND_TEST_STANDBY_DOES";

/// The variable that names the folder a stand-in writes to.
const FOLDER: &str = "OFFHAND_TEST_STANDBY_FOLDER";

const THIS: &str = "run::standby_tests::a_stand_in_for_a_harness_that_waits";

/// Long enough for a program that answers at once on a busy machine.
const PATIENCE: Duration = Duration::from_secs(60);

/// A folder in the temporary folder that the stand-ins of one test write
/// to, removed with all it holds when the test ends.
struct Folder(PathBuf);

impl Folder {
    fn new(test: &str) -> Self {
        let name = format!("offhand-run-standby-{}-{test}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).expect("the temporary folder takes a folder");
        Self(folder)
    }

    /// This test program, started again to do `does` in place of a
    /// harness.
    fn stand_in(&self, does: &str) -> Command {
        let mut command = Command::new(std::env::current_exe().expect("this program"));
        command.args([THIS, "--exact", "--nocapture"]);
        command.env(DOES, does).env(FOLDER, &self.0);
        command
    }

    /// How many stand-ins have started.
    fn started(&self) -> usize {
        marks(&self.0.join("started"))
    }

    /// Whether `count` stand-ins have started, once those that are on
    /// their way have.
    fn reaches(&self, count: usize) -> bool {
        let late = Instant::now() + PATIENCE;
        while self.started() < count && Instant::now() < late {
            thread::sleep(Duration::from_millis(5));
        }
        self.started() == count
    }

    /// How much the stand-ins have written while they ran.
    fn beats(&self) -> usize {
        fs::read(self.0.join("beat")).map_or(0, |beats| beats.len())
    }

    /// Whether a stand-in ran and none runs now: none writes any more.
    fn all_gone(&self) -> bool {
        let before = self.beats();
        thread::sleep(Duration::from_millis(300));
        before > 0 && self.beats() == before
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        _ = fs::remove_dir_all(&self.0);
    }
}

/// Adds one byte to `file`.
fn mark(file: &Path) {
    let file = OpenOptions::new().create(true).append(true).open(file);
    _ = file.and_then(|mut file| file.write_all(b"."));
}

/// How many bytes `file` holds.
fn marks(file: &Path) -> usize {
    fs::read(file).map_or(0, |marks| marks.len())
}

/// Run as a test it does nothing. Started by `Folder::stand_in` it is a
/// harness that waits for its turn: it says that it started, writes for
/// as long as it runs, and reads its standard input to the end. `turn`
/// then closes the turn with a reply that says how much it was told and
/// the task's first word; `error` closes it with an error; and `mute`
/// never answers. None ends by itself. One that answers does so only once
/// the stand-in for the next turn has started, so a test knows that one
/// waited.
#[test]
fn a_stand_in_for_a_harness_that_waits() {
    let Ok(does) = std::env::var(DOES) else {
        return;
    };
    let folder = PathBuf::from(std::env::var_os(FOLDER).expect("a folder to write to"));
    let beat = folder.join("beat");
    mark(&beat);
    mark(&folder.join("started"));
    thread::spawn(move || {
        loop {
            mark(&beat);
            thread::sleep(Duration::from_millis(20));
        }
    });
    let mut heard = String::new();
    let read = io::stdin().read_to_string(&mut heard);
    read.expect("standard input is text");
    let turn: Value = serde_json::from_str(&heard).expect("one line of JSON");
    let said = turn["message"]["content"][0]["text"].as_str();
    let said = said.expect("the text of a turn");
    let word = said.split_whitespace().nth(2).unwrap_or_default();
    let (started, asked) = (folder.join("started"), folder.join("asked"));
    mark(&asked);
    while does != "mute" && marks(&started) <= marks(&asked) {
        thread::sleep(Duration::from_millis(5));
    }
    let closing = match does.as_str() {
        "turn" => serde_json::json!({
            "type": "result", "subtype": "success", "is_error": false,
            "result": format!("fail \"{} {word}\"\n", said.len()),
        }),
        "error" => serde_json::json!({
            "type": "result", "subtype": "success", "is_error": true,
            "result": "click #1",
        }),
        "mute" => loop {
            thread::sleep(PATIENCE);
        },
        other => panic!("the stand-in does not know `{other}`"),
    };
    let mut out = io::stdout();
    writeln!(out, "{{\"type\":\"system\"}}\n{closing}").expect("it prints");
    out.flush().expect("it prints");
    // As a harness that takes its time to end: for good, unless ended.
    thread::sleep(PATIENCE * 10);
}

#[test]
fn claude_waits_with_the_options_of_a_reply_and_the_turn_in_no_argument() {
    let command = claude(Path::new("/bin/claude"), "haiku", "RULES");
    let args = command.get_args().map(OsStr::to_string_lossy);
    // The options of a program that is asked at once, but for the format.
    // Two spaces: an argument that is empty.
    let named = "-p --input-format stream-json --output-format stream-json --verbose \
                 --no-session-persistence --tools  --strict-mcp-config --mcp-config \
                 {\"mcpServers\":{}} --setting-sources  --model haiku --system-prompt RULES";
    assert_eq!(
        args.collect::<Vec<_>>(),
        named.split(' ').collect::<Vec<_>>()
    );
    assert_eq!(command.get_program(), "/bin/claude");
}

#[test]
fn a_turn_is_one_line_of_json_and_the_reply_is_in_the_line_that_closes_it() {
    let said = "The task:\nsay \"hi\"\n\nThe window:\n#1 field \"Name\"=\"žluťoučký\"\n";
    let written = line(said);
    assert_eq!(written.matches('\n').count(), 1);
    assert!(written.ends_with('\n'));
    let turn: Value = serde_json::from_str(&written).expect("JSON");
    assert_eq!(turn["type"], "user");
    assert_eq!(turn["message"]["role"], "user");
    assert_eq!(turn["message"]["content"][0]["text"], said);

    // What Claude Code 2.1.353 prints for a turn, cut short, after a line
    // that is no JSON. A reply's own lines are inside a string.
    let closing = |result: &str| {
        format!(
            "running 1 test\n{{\"type\":\"system\",\"subtype\":\"init\",\"tools\":[]}}\n\
             {{\"type\":\"assistant\",\"message\":{{\"content\":[{{\"type\":\"text\",\"text\":\
             \"click #9\"}}]}}}}\n{result}\n"
        )
    };
    let good = r#"{"type":"result","subtype":"success","is_error":false,"result":"\nclick #1\nkey enter\n"}"#;
    assert_eq!(
        reply_of(&closing(good)),
        Ok("click #1\nkey enter".to_owned())
    );

    let none = ModelError::Transient("the harness ended well and printed no reply".to_owned());
    let blank = r#"{"type":"result","subtype":"success","is_error":false,"result":" \n"}"#;
    let absent = r#"{"type":"result","subtype":"success","is_error":false}"#;
    for printed in [
        closing(blank),
        closing(absent),
        closing("click #1"),
        String::new(),
    ] {
        assert_eq!(reply_of(&printed), Err(none.clone()), "{printed}");
    }
    // A turn that closed with an error gives no reply, whatever it holds.
    for bad in [
        r#"{"type":"result","subtype":"success","is_error":true,"result":"click #1"}"#,
        r#"{"type":"result","subtype":"error_during_execution","is_error":false,"result":"click #1"}"#,
        r#"{"type":"result","subtype":"success","result":"click #1"}"#,
    ] {
        let error = reply_of(&closing(bad)).expect_err(bad);
        assert!(
            matches!(&error, ModelError::Final(why) if why.contains("answered with an error")),
            "{error:?}"
        );
    }
}

#[test]
fn each_turn_is_answered_by_the_program_started_ahead_with_its_rules() {
    let folder = Folder::new("ahead");
    let mut standby = Standby::default();
    let start = || folder.stand_in("turn");
    // Longer than a pipe holds.
    let long = format!("The task:\nfirst {}", "#2\n".repeat(60_000));
    let ask = |standby: &mut Standby, rules: &str, said: &str| {
        standby.reply(&start, rules, said, PATIENCE, &mut || false)
    };

    // The first turn starts its own program and the one for the next.
    let first = ask(&mut standby, "RULES", &long);
    assert_eq!(first, Ok(format!("fail \"{} first\"", long.len())));
    assert_eq!(folder.started(), 2);
    // The second is answered by that one, and starts a third.
    let second = ask(&mut standby, "RULES", "The task:\nsecond");
    assert_eq!(second, Ok("fail \"16 second\"".to_owned()));
    assert_eq!(folder.started(), 3);
    // Other rules: the third was given the old ones, so it is not asked,
    // and this turn starts its own program and one more.
    let third = ask(&mut standby, "OTHER RULES", "The task:\nthird");
    assert_eq!(third, Ok("fail \"15 third\"".to_owned()));
    assert!(folder.reaches(5), "{}", folder.started());

    // The one that waits is ended with what holds it.
    drop(standby);
    assert!(folder.all_gone());
}

#[test]
fn no_program_is_kept_after_a_reply_that_failed() {
    let folder = Folder::new("failed");
    let mut standby = Standby::default();
    let error = standby.reply(
        &|| folder.stand_in("error"),
        "RULES",
        "The task:\nany",
        PATIENCE,
        &mut || false,
    );
    assert!(
        matches!(&error, Err(ModelError::Final(why)) if why.contains("answered with an error")),
        "{error:?}"
    );
    assert_eq!(folder.started(), 2);
    assert!(folder.all_gone());

    // Nor after one that did not come in time: the program that was asked
    // and the one that waited are both ended.
    let folder = Folder::new("late");
    let started = Instant::now();
    let late = standby.reply(
        &|| folder.stand_in("mute"),
        "RULES",
        "The task:\nany",
        Duration::from_secs(2),
        &mut || false,
    );
    assert!(
        matches!(&late, Err(ModelError::Transient(why)) if why.contains("no reply in 2000 ms")),
        "{late:?}"
    );
    assert!(started.elapsed() < PATIENCE);
    assert!(folder.all_gone());

    // A program that is not there does not start, and says so.
    let gone = standby.reply(
        &|| Command::new(folder.0.join("no-such-harness")),
        "RULES",
        "The task:\nany",
        PATIENCE,
        &mut || false,
    );
    assert!(
        matches!(&gone, Err(ModelError::Final(why)) if why.starts_with("the harness did not start: ")),
        "{gone:?}"
    );
}

/// A model that asks the stand-in as `Harness` asks its program with
/// `harness.standby` on. It looks at the stop only once two stand-ins
/// run, so the test knows that there were two programs to end.
struct Waiting<'a> {
    folder: &'a Folder,
    does: &'static str,
    standby: Standby,
}

impl Model for Waiting<'_> {
    fn reply(
        &mut self,
        turn: &Turn<'_>,
        stopped: &mut dyn FnMut() -> bool,
    ) -> Result<String, ModelError> {
        let folder = self.folder;
        let start = || folder.stand_in(self.does);
        let mut stopped = || folder.started() > 1 && folder.beats() > 0 && stopped();
        let (rules, said) = (turn.instructions, turn.message());
        self.standby
            .reply(&start, rules, &said, PATIENCE * 10, &mut stopped)
    }
}

/// The end of a run on the fake desktop whose model is the stand-in that
/// does `does`. `presses` scripts the stop key for it, and the model is
/// let go when this returns, as a run lets its harness go.
fn run_asking(folder: &Folder, does: &'static str, presses: &[&[Instant]]) -> Value {
    let config = Temporary::new(&format!("standby-{does}.toml"), "");
    let script = Temporary::new(&format!("standby-{does}.txt"), "");
    let line = ["run", "tidy up", "--mode", "background", "--app", "mail"];
    let files = ["--config".to_owned(), config.path(), "--script".to_owned()];
    let line = line.map(str::to_owned).into_iter().chain(files);
    let Ok(Cli::Run(args)) = parse(line.chain([script.path()])) else {
        panic!("the arguments of run parse");
    };
    let mut platform = desktop();
    for moments in presses {
        platform.press(moments);
    }
    let waiting = Waiting {
        folder,
        does,
        standby: Standby::default(),
    };
    let ran = run_streamed(
        &args,
        None,
        |_: &str| waiting,
        |_: &Config, _| Ok(&mut platform as &mut dyn Platform),
    );
    ran.expect("the run starts").to_json()
}

#[test]
fn a_run_leaves_no_program_behind_when_its_task_ends_or_its_harness_fails() {
    // The first reply ends the task, and the program for a second reply
    // waits by then.
    let ended = Folder::new("run-ended");
    let data = run_asking(&ended, "turn", &[]);
    assert_eq!(data["end"]["state"], "failed");
    assert_eq!(data["steps"].as_array().map(Vec::len), Some(1));
    assert_eq!(ended.started(), 2);
    assert!(ended.all_gone());

    let failed = Folder::new("run-failed");
    let data = run_asking(&failed, "error", &[]);
    assert_eq!(data["end"]["state"], "model");
    assert_eq!(failed.started(), 2);
    assert!(failed.all_gone());
}

#[test]
fn the_stop_key_ends_the_program_that_is_asked_and_the_one_that_waits() {
    let folder = Folder::new("run-stopped");
    // The first read of the window starts the watch on the stop key. The
    // model's first look at it sees no press, and its second sees two.
    let start = Instant::now();
    let presses: [&[Instant]; 2] = [&[], &[start, start + Duration::from_millis(300)]];
    let data = run_asking(&folder, "mute", &presses);

    assert_eq!(data["end"]["state"], "stopped");
    assert_eq!(data["steps"].as_array().map(Vec::len), Some(0));
    // Well before the reply was given up on.
    assert!(start.elapsed() < PATIENCE);
    assert_eq!(folder.started(), 2);
    assert!(folder.all_gone());
}
