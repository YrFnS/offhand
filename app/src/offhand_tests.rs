use std::fs;

use super::*;

/// A folder of its own with a fake `offhand` in it (examples/fake-offhand.rs)
/// that answers what the test writes beside it.
pub struct Fake(PathBuf);

impl Fake {
    pub fn new(test: &str) -> Self {
        let own = env::current_exe().unwrap();
        // Cargo builds the examples before it runs the tests, into
        // `examples` in one of the folders above them.
        let built = own
            .ancestors()
            .map(|folder| folder.join(format!("examples/fake-offhand{EXE_SUFFIX}")))
            .find(|fake| fake.is_file())
            .expect("the example `fake-offhand`: run `cargo test` without `--bin`");
        let folder = built.with_file_name(format!("fake-{}-{test}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        // The same file under another name, and no copy: a virus scanner
        // holds up the first run of a new program for seconds.
        fs::hard_link(built, folder.join(format!("offhand{EXE_SUFFIX}"))).unwrap();
        Self(folder)
    }

    pub fn says(self, file: &str, text: &str) -> Self {
        fs::write(self.0.join(file), text).unwrap();
        self
    }

    /// Changes what `file` says while the fake is in use.
    pub fn answers(&self, file: &str) -> impl Fn(&str) + 'static {
        let file = self.0.join(file);
        move |text| fs::write(&file, text).unwrap()
    }

    pub fn offhand(&self) -> Offhand {
        Offhand {
            named: Some(self.0.join(format!("offhand{EXE_SUFFIX}"))),
            // For a test computer that is busy with other tests.
            limit: Duration::from_secs(60),
        }
    }

    pub fn calls(&self) -> Vec<String> {
        self.log("calls.log")
    }

    /// The calls with each argument apart, as `["stop", "--all"]`.
    pub fn arguments(&self) -> Vec<String> {
        self.log("arguments.log")
    }

    fn log(&self, file: &str) -> Vec<String> {
        let log = fs::read_to_string(self.0.join(file)).unwrap_or_default();
        log.lines().map(str::to_owned).collect()
    }
}

impl Drop for Fake {
    fn drop(&mut self) {
        // A folder left behind in the target folder harms no other test.
        _ = fs::remove_dir_all(&self.0);
    }
}

pub fn agent(number: u32, process: u32) -> String {
    format!(
        r#"{{"number":{number},"id":"a{process}","process":{process},"client":"codex","mode":"background","desktop":"own","window":null,"state":"ready","started":100}}"#
    )
}

pub fn list(agents: &[String]) -> String {
    let agents = agents.join(",");
    format!(r#"{{"version":1,"ok":true,"command":"agents","data":{{"agents":[{agents}]}}}}"#)
}

fn failure(fake: &Fake) -> (Trouble, String) {
    let failure = fake.offhand().agents().unwrap_err();
    (failure.trouble, failure.detail)
}

#[test]
fn lists_agents_by_number_and_each_once() {
    let fake = Fake::new("lists").says(
        "agents.out",
        &list(&[agent(3, 30), agent(2, 20), agent(3, 30)]),
    );
    let agents = fake.offhand().agents().unwrap();
    let numbers: Vec<u32> = agents.iter().map(|agent| agent.number).collect();
    assert_eq!(numbers, [2, 3]);
    assert_eq!(fake.calls(), ["agents --json"]);
}

#[test]
fn says_what_offhand_says_is_wrong() {
    let fake = Fake::new("refused").says(
        "agents.out",
        r#"{"version":1,"ok":false,"command":"agents","error":{"code":"io","message":"the folder\nis gone"}}"#,
    );
    let fake = fake.says("agents.code", "1");
    assert_eq!(
        failure(&fake),
        (Trouble::Refused, "the folder is gone".into())
    );
}

#[test]
fn an_older_offhand_says_it_knows_no_such_command() {
    let fake = Fake::new("older")
        .says("agents.err", "offhand: unknown command `agents`\n")
        .says("agents.code", "2");
    assert_eq!(
        failure(&fake),
        (Trouble::Refused, "unknown command `agents`".into())
    );
}

#[test]
fn an_answer_that_is_not_the_contract_is_unreadable() {
    for (name, said) in [
        ("cut", r#"{"version":1,"ok":true,"data":{"agents":["#),
        ("words", "2 agents"),
        ("empty-object", "{}"),
        (
            "other-state",
            r#"{"data":{"agents":[{"number":1,"process":1,"client":"c","desktop":"own","window":null,"state":"dancing","started":1}]}}"#,
        ),
    ] {
        let fake = Fake::new(name).says("agents.out", said);
        assert_eq!(failure(&fake).0, Trouble::Unreadable, "{said}");
    }
}

#[test]
fn an_answer_without_end_is_cut() {
    let fake = Fake::new("endless").says("agents.out", &"[".repeat(3 * 1024 * 1024));
    assert_eq!(failure(&fake).0, Trouble::Unreadable);
}

#[test]
fn silence_gives_the_exit_code() {
    let fake = Fake::new("silent").says("agents.code", "7");
    assert_eq!(failure(&fake), (Trouble::Silent, "7".into()));
    // What a crash prints is no refusal, so a stop stays in doubt.
    let fake = fake.says("agents.err", "thread 'main' panicked at main.rs\n");
    assert_eq!(failure(&fake), (Trouble::Silent, "7".into()));
}

#[test]
fn a_call_that_hangs_is_ended_at_its_limit() {
    let fake = Fake::new("hangs").says("agents.hang", "");
    let mut offhand = fake.offhand();
    offhand.limit = Duration::from_secs(1);
    let asked = Instant::now();
    let failure = offhand.agents().unwrap_err();
    assert_eq!(
        (failure.trouble, failure.detail.as_str()),
        (Trouble::NoAnswer, "1")
    );
    assert!(asked.elapsed() < Duration::from_secs(20));
    // The fake writes to this file for as long as it runs.
    let written = || fs::metadata(fake.0.join("agents.hang")).unwrap().len();
    let at_the_end = written();
    thread::sleep(Duration::from_millis(500));
    assert_eq!(written(), at_the_end);
}

#[test]
fn a_path_that_holds_nothing_is_not_found() {
    let offhand = Offhand::new(Some("no-such-offhand".into()));
    let failure = offhand.agents().unwrap_err();
    assert_eq!(
        (failure.trouble, failure.detail.as_str()),
        (Trouble::NotFound, "no-such-offhand")
    );
}

#[test]
fn a_file_that_is_no_program_does_not_start() {
    let fake = Fake::new("no-program").says("words.txt", "words");
    let offhand = Offhand::new(Some(fake.0.join("words.txt")));
    assert_eq!(offhand.agents().unwrap_err().trouble, Trouble::NotStarted);
}

#[test]
fn stops_the_agent_the_person_saw() {
    let fake = Fake::new("stops")
        .says("agents.out", &list(&[agent(2, 20)]))
        .says("stop.out", r#"{"data":{"stopped":[2]}}"#);
    assert_eq!(fake.offhand().stop("2", "a20"), Ok(Stop::Stopped));
    assert_eq!(fake.calls(), ["agents --json", "stop 2 --id a20 --json"]);
}

#[test]
fn leaves_another_agent_with_the_same_number_alone() {
    let fake = Fake::new("another").says("agents.out", &list(&[agent(2, 21)]));
    assert_eq!(fake.offhand().stop("2", "a20"), Ok(Stop::Another));
    assert_eq!(fake.offhand().stop("5", "a50"), Ok(Stop::Ended));
    assert_eq!(fake.calls(), ["agents --json", "agents --json"]);
}

#[test]
fn an_offhand_that_names_no_id_cannot_be_read() {
    let old = list(&[agent(2, 20).replace(r#""id":"a20","#, "")]);
    let fake = Fake::new("no-id").says("agents.out", &old);
    assert_eq!(failure(&fake).0, Trouble::Unreadable);
}

#[test]
fn says_when_offhand_left_the_agent_running() {
    let fake = Fake::new("left")
        .says("agents.out", &list(&[agent(2, 20)]))
        .says("stop.out", r#"{"data":{"stopped":[]}}"#);
    assert_eq!(fake.offhand().stop("2", "a20"), Ok(Stop::LeftRunning));
}

#[test]
fn a_stop_without_a_readable_answer_is_in_doubt() {
    let fake = Fake::new("doubt").says("agents.out", &list(&[agent(2, 20)]));
    let silent = Failure::new(Trouble::Silent, "7");
    let fake = fake.says("stop.code", "7");
    assert_eq!(fake.offhand().stop("2", "a20"), Ok(Stop::InDoubt(silent)));
    assert!(Failure::new(Trouble::NoAnswer, "5").leaves_doubt());
    assert!(Failure::new(Trouble::Unreadable, "").leaves_doubt());
    // An answer that says no, and a stop that never ran, leave none.
    let refusal = r#"{"error":{"message":"no"}}"#;
    let fake = fake.says("stop.out", refusal);
    let refused = Failure::new(Trouble::Refused, "no");
    assert_eq!(fake.offhand().stop("2", "a20"), Err(refused));
    let fake = fake.says("agents.out", "cut");
    let calls = fake.calls().len();
    assert!(fake.offhand().stop("2", "a20").is_err());
    assert_eq!(fake.calls()[calls..], ["agents --json"]);
}

#[test]
fn a_stop_that_fails_for_many_names_each() {
    let why = "The process cannot access the file. (os error 32)";
    let missed: Vec<String> = (10..110)
        .map(|number| format!("agent {number} ({why})"))
        .collect();
    let said = format!("not stopped: {}. Stopped: 1, 3", missed.join(", "));
    let answer = format!(r#"{{"error":{{"message":"{said}"}}}}"#);
    let fake = Fake::new("many").says("stop.out", &answer);
    assert_eq!(fake.offhand().stop_all().unwrap_err().detail, said);
}

#[test]
fn looks_beside_itself_then_on_the_path_and_in_no_relative_folder() {
    let own = env::current_exe().unwrap();
    let (beside, other) = (own.parent().unwrap(), env::temp_dir());
    let relative = Path::new("bin");
    let path = env::join_paths([relative, Path::new("."), Path::new(""), &other]).unwrap();
    let found: Vec<PathBuf> = folders(&own, &path).collect();
    assert_eq!(found, [beside, &other]);
    assert_eq!(folders(Path::new(""), &path).count(), 1);
}

#[test]
fn stops_all_without_reading_the_list() {
    let fake = Fake::new("all").says("stop.out", r#"{"data":{"stopped":[2,3]}}"#);
    assert_eq!(fake.offhand().stop_all(), Ok(2));
    assert_eq!(fake.calls(), ["stop --all --json"]);
}
