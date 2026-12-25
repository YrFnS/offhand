//! The history of `offhand run`: nothing is kept unless it is on, what is
//! kept, how it is listed, and that it is deleted.

use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use offhand_core::config::Config;
use offhand_core::desktop::Desktop;
use offhand_core::error::ErrorCode;
use offhand_core::modes::Mode;
use offhand_core::output;
use offhand_core::platform::Platform;
use serde_json::{Value, json};

use crate::args::{Cli, HistoryArgs, parse};
use crate::history::{Finished, list, moment, record, run};
use crate::run::run_on;
use crate::test_desktop::{desktop, golden};

/// A folder with a config file, removed when the test ends.
struct Folder(PathBuf);

impl Folder {
    fn new(test: &str, settings: &str) -> Self {
        let name = format!("offhand-history-{}-{test}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        _ = fs::remove_dir_all(&folder);
        fs::create_dir(&folder).expect("the temporary folder takes a folder");
        fs::write(folder.join("config.toml"), format!("[run]\n{settings}")).unwrap();
        Self(folder)
    }

    fn config(&self) -> PathBuf {
        self.0.join("config.toml")
    }

    fn file(&self) -> PathBuf {
        self.0.join("history.jsonl")
    }

    fn history(&self, delete: bool) -> Result<(String, Value), offhand_core::error::Error> {
        run(&HistoryArgs {
            delete,
            config: Some(self.config()),
            json: false,
        })
    }

    /// Works on a task that ends at its second reply.
    fn work(&self) {
        let script = format!("{}/tests/fixtures/run_done.txt", env!("CARGO_MANIFEST_DIR"));
        let config = self.config().display().to_string();
        let line = ["run", "open Ana's message", "--script", &script];
        let line = line
            .into_iter()
            .chain(["--config", &config, "--app", "mail"]);
        let Ok(Cli::Run(args)) = parse(line.map(str::to_owned)) else {
            panic!("the arguments of run parse");
        };
        let mut platform = desktop();
        run_on(
            &args,
            |_: &Config, _| Ok(&mut platform as &mut dyn Platform),
        )
        .expect("the run starts");
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn nothing_is_kept_unless_the_person_turned_it_on() {
    let folder = Folder::new("off", "");
    folder.work();
    assert!(!folder.file().exists());
    let (text, data) = folder.history(false).expect("an empty list");
    assert!(text.starts_with("no task is in the history "), "{text}");
    assert!(text.ends_with("new tasks are not added: run.history is off\n"));
    assert_eq!((&data["on"], &data["tasks"]), (&json!(false), &json!([])));
}

#[test]
fn a_task_that_ended_is_kept_with_no_word_of_the_model_or_the_screen() {
    let folder = Folder::new("on", "history = true");
    folder.work();
    folder.work();
    let kept = fs::read_to_string(folder.file()).expect("the list was made");
    let lines: Vec<Value> = kept
        .lines()
        .map(|line| serde_json::from_str(line).expect("a line of JSON"))
        .collect();
    assert_eq!(lines.len(), 2);
    let mut keys: Vec<&String> = lines[0].as_object().unwrap().keys().collect();
    keys.sort();
    assert_eq!(
        keys,
        [
            "desktop",
            "ended",
            "millis",
            "mode",
            "new_tasks",
            "state",
            "steps",
            "task"
        ]
    );
    assert_eq!(lines[0]["task"], "open Ana's message");
    assert_eq!(lines[0]["mode"], "dry-run");
    let (_, data) = folder.history(false).expect("a list");
    assert_eq!(data["tasks"], Value::from(lines));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = fs::metadata(folder.file()).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}

#[test]
fn it_is_deleted_as_a_whole_and_another_file_is_not() {
    let folder = Folder::new("delete", "history = true");
    folder.work();
    let (text, data) = folder.history(true).expect("it is deleted");
    assert!(
        text.starts_with("deleted the history of 1 task: "),
        "{text}"
    );
    assert_eq!(data["deleted"], 1);
    assert!(!folder.file().exists());
    let (text, _) = folder.history(true).expect("nothing is there");
    assert!(text.starts_with("there was no history to delete"), "{text}");
    // A file of the person's that the config names by mistake.
    fs::write(folder.file(), "dear diary\n").unwrap();
    folder.work();
    let kept = folder.history(true).expect_err("it is not offhand's");
    assert_eq!(kept.code, ErrorCode::Refused);
    assert!(folder.file().exists());
    let (text, data) = folder.history(false).expect("the rest is listed");
    assert!(text.contains("1 lines of "), "{text}");
    assert_eq!(data["other_lines"], 1);
}

#[test]
fn the_list_and_its_json_are_a_contract() {
    let one = |task, new_tasks, state, steps, millis| Finished {
        task,
        new_tasks,
        mode: Mode::Background,
        desktop: Desktop::Person,
        state,
        steps,
        took: Duration::from_millis(millis),
    };
    let new = [(1, "write to Ana".to_owned())];
    let records = [
        record(
            1_798_189_200,
            &one("open Ana's\nmessage", &[], "done", 1, 900),
        ),
        record(
            1_798_192_861,
            &one("write to Sam", &new, "max_steps", 30, 61_000),
        ),
    ];
    let settings = offhand_core::config::Run {
        history: true,
        ..Default::default()
    };
    let (text, data) = list(&settings, &PathBuf::from("history.jsonl"), &records, 0);
    assert_eq!(text, golden("history.txt"));
    let json = format!("{:#}\n", output::success("history", data));
    assert_eq!(json, golden("history.json"));
}

#[test]
fn a_moment_is_a_day_and_a_time() {
    for (seconds, said) in [
        (0, "1970-01-01 00:00 UTC"),
        (951_782_399, "2000-02-28 23:59 UTC"),
        (951_782_400, "2000-02-29 00:00 UTC"),
        (951_868_800, "2000-03-01 00:00 UTC"),
        (1_704_067_199, "2023-12-31 23:59 UTC"),
        (4_107_542_400, "2100-03-01 00:00 UTC"),
    ] {
        assert_eq!(moment(seconds), said);
    }
}
