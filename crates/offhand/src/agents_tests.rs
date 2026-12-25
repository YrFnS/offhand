//! `offhand agents` and `offhand stop`: what they print is a contract that
//! a program which shows the agents is built on.

use std::fs;
use std::path::PathBuf;
use std::thread;

use offhand_core::agents::{Seat, State};
use offhand_core::config::Config;
use offhand_core::desktop::Desktop;
use offhand_core::error::ErrorCode;
use offhand_core::modes::Mode;
use offhand_core::perception::Bounds;
use offhand_core::platform::{MadeBy, Window, WindowHandle};
use serde_json::json;

use crate::act_tests::{act, observed};
use crate::agents::{halt, seat, show};
use crate::args::{ListArgs, StopArgs};
use crate::test_desktop::desktop;

/// A folder of the test's own, with a config file that puts the list in it.
pub struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        _ = fs::remove_dir_all(&self.0);
    }
}

thread_local! {
    /// The runner gives each test a thread of its own.
    static OWN: Scratch = Scratch::new(&format!("{:?}", thread::current().id()));
}

/// What stands for `.offhand` in the home folder in a unit test: a folder
/// of its own, so that no two share a list and none sees the person's.
pub fn shared_folder() -> Option<PathBuf> {
    Some(OWN.with(|own| own.0.clone()))
}

impl Scratch {
    pub fn new(name: &str) -> Self {
        let name = format!("offhand-agents-command-{}-{name}", std::process::id());
        let scratch = Self(std::env::temp_dir().join(name));
        fs::create_dir_all(&scratch.0).unwrap();
        let text = format!("[agents]\nfolder = '{}'\n", scratch.list().display());
        fs::write(scratch.file(), text).unwrap();
        scratch
    }

    pub fn file(&self) -> PathBuf {
        self.0.join("config.toml")
    }

    fn list(&self) -> PathBuf {
        self.0.join("deep").join("agents")
    }

    /// Puts a file where the folder of the list should be made, until what
    /// this returns is called.
    pub fn shut(&self) -> impl FnOnce() + use<> {
        let deep = self.0.join("deep");
        fs::write(&deep, "").unwrap();
        move || fs::remove_file(deep).unwrap()
    }

    pub fn config(&self) -> Config {
        Config::from_toml(&fs::read_to_string(self.file()).unwrap()).unwrap()
    }

    pub fn agent(&self, client: &str, mode: Mode, desktop: Desktop) -> Seat {
        let seat = seat(&self.config(), client, mode, desktop).unwrap();
        seat.listed().unwrap();
        seat
    }

    pub fn show(&self) -> (String, serde_json::Value) {
        let config = Some(self.file());
        show(&ListArgs { config, json: true }).unwrap()
    }

    pub fn halt(&self, number: Option<u32>) -> StopArgs {
        StopArgs {
            number,
            id: None,
            config: Some(self.file()),
            json: true,
        }
    }
}

fn window(app: &str, title: &str) -> Window {
    Window {
        handle: WindowHandle(103),
        app: app.to_owned(),
        title: title.to_owned(),
        bounds: Bounds {
            x: 0,
            y: 0,
            width: 1,
            height: 1,
        },
        focused: false,
    }
}

#[test]
fn the_json_of_the_list_has_these_names_and_no_other() {
    let scratch = Scratch::new("json");
    // Nobody ever joined, so the folder is not there.
    let (text, data) = scratch.show();
    assert_eq!(
        (text.as_str(), data),
        ("no agent is at work\n", json!({ "agents": [] }))
    );
    let one = scratch.agent("claude-code", Mode::Background, Desktop::Own);
    let two = scratch.agent("run", Mode::Drive, Desktop::Person);
    one.windows(&[&window("charmap", "Character Map")]);
    let (kin, made_by) = (&mut |_| Ok(Vec::new()), &mut |_| MadeBy::Unknown);
    (one.claim(None, WindowHandle(103), kin, made_by)).unwrap();
    one.working().unwrap();
    two.rests(State::Paused);
    let (text, mut data) = scratch.show();
    let process = std::process::id();
    for agent in data["agents"].as_array_mut().unwrap() {
        // A session's own, in hex.
        let id = agent["id"].take();
        u64::from_str_radix(id.as_str().unwrap(), 16).unwrap();
        // Whole seconds since 1970.
        assert!(agent["started"].take().as_u64().unwrap() > 1_700_000_000);
    }
    let wanted = json!({ "agents": [
        {
            "number": 1, "id": null, "process": process, "client": "claude-code", "mode": "background",
            "desktop": "own", "window": {
                "app": "charmap", "title": "Character Map", "claimed": true,
            },
            "state": "working", "started": null,
        },
        {
            "number": 2, "id": null, "process": process, "client": "run", "mode": "drive",
            "desktop": "person", "window": null, "state": "paused", "started": null,
        },
    ] });
    assert_eq!(data, wanted);
    let lines = format!(
        "1 \"claude-code\" working background own pid {process} window \"charmap\" \"Character \
         Map\" claimed\n2 \"run\" paused drive person pid {process} window none\n"
    );
    assert_eq!(text, lines);
}

#[test]
fn a_hostile_name_or_title_stays_on_its_line() {
    let scratch = Scratch::new("hostile");
    let seat = scratch.agent("a\"\n9 \"b", Mode::Background, Desktop::Person);
    seat.windows(&[&window("x\u{1b}[2J", "\u{202e}title\r\n9 \"c\" ready")]);
    let (text, _) = scratch.show();
    assert_eq!(text.lines().count(), 1, "{text}");
    assert!(text.starts_with("1 \"a\\\"\\n9 \\\"b\" ready "), "{text}");
    let all = |c: char| c == '\n' || !c.is_control();
    assert!(
        text.chars().all(all) && !text.contains('\u{202e}'),
        "{text}"
    );
    let (text, _) = halt(&scratch.halt(None)).unwrap();
    assert_eq!(text, "stopped agent 1 \"a\\\"\\n9 \\\"b\"\n");
}

#[test]
fn stop_says_whom_it_stopped() {
    let scratch = Scratch::new("stop");
    let (text, data) = halt(&scratch.halt(None)).unwrap();
    assert_eq!(
        (text.as_str(), data),
        ("no agent is at work\n", json!({ "stopped": [] }))
    );
    let agents = ["a", "b", "c"].map(|name| scratch.agent(name, Mode::Background, Desktop::Own));
    let (text, data) = halt(&scratch.halt(Some(2))).unwrap();
    assert_eq!(
        (text.as_str(), data),
        ("stopped agent 2 \"b\"\n", json!({ "stopped": [2] }))
    );
    let asked = agents.each_ref().map(Seat::stop_asked);
    assert_eq!(asked, [false, true, false]);
    // The agent has not looked, and the list says so already.
    assert_eq!(scratch.show().1["agents"][1]["state"], "stopped");
    let error = halt(&scratch.halt(Some(9))).unwrap_err();
    assert_eq!(error.code, ErrorCode::InvalidArgs);
    let (_, data) = halt(&scratch.halt(None)).unwrap();
    assert_eq!(data, json!({ "stopped": [1, 2, 3] }));
    // By id, only while the number has that session.
    let id = scratch.show().1["agents"][0]["id"].clone();
    let mut one = scratch.halt(Some(1));
    one.id = id.as_str().map(str::to_owned);
    assert_eq!(halt(&one).unwrap().1, json!({ "stopped": [1] }));
    one.number = Some(2);
    assert_eq!(halt(&one).unwrap_err().code, ErrorCode::InvalidArgs);
}

#[test]
fn a_folder_that_cannot_be_used_refuses_a_batch_until_it_can() {
    let scratch = Scratch::new("unusable");
    let open = scratch.shut();
    let config = scratch.config();
    let joined = seat(&config, "act", Mode::Background, Desktop::Person).unwrap();
    let made = format!("making the folder {}: ", scratch.list().display());
    let error = joined.working().unwrap_err();
    assert_eq!(error.code, ErrorCode::Refused);
    assert!(error.message.contains(&made), "{error}");
    open();
    joined.working().unwrap();
    assert_eq!(scratch.show().1["agents"][0]["state"], "working");
    // A dry run is no agent anywhere.
    assert!(seat(&config, "act", Mode::DryRun, Desktop::Person).is_none());
}

#[test]
fn act_runs_no_line_that_acts_without_a_place_in_the_list() {
    let mut platform = desktop();
    let (mark, _) = observed(&mut platform, &[]);
    let line = ["--mode", "background", "--app", "mail", "--snapshot", &mark];
    // A file where this test's own list should be.
    let list = shared_folder().unwrap().join("agents");
    fs::write(&list, "").unwrap();
    let refused = act(&mut platform, &[&line[..], &["click #7"]].concat());
    let error = refused.err().expect("nobody would see it");
    assert_eq!(error.code, ErrorCode::Refused);
    assert!(
        error.message.contains(&list.display().to_string()),
        "{error}"
    );
    assert!(platform.received().is_empty());
    act(&mut platform, &[&line[..], &["wait 1"]].concat()).unwrap();
    fs::remove_file(list).unwrap();
    act(&mut platform, &[&line[..], &["click #7"]].concat()).unwrap();
    assert_eq!(platform.received().len(), 1);
}

#[test]
fn an_agent_of_which_nothing_can_be_read_is_shown_and_never_passed_over() {
    let scratch = Scratch::new("unknown");
    let known = scratch.agent("a", Mode::Background, Desktop::Own);
    let silent = scratch.agent("b", Mode::Background, Desktop::Own);
    fs::write(scratch.list().join("2.json"), "{}").unwrap();
    let (text, mut data) = scratch.show();
    let id = data["agents"][1]["id"].take();
    assert!(id.is_string(), "{data}");
    let unknown = json!({
        "number": 2, "id": null, "process": null, "client": null, "mode": null, "desktop": null,
        "window": null, "state": null, "started": null,
    });
    assert_eq!(data["agents"][1], unknown);
    let line = "2 unknown: a process has this number, and what it says of itself cannot be read";
    assert_eq!(text.lines().nth(1), Some(line));
    let (text, data) = halt(&scratch.halt(Some(2))).unwrap();
    assert_eq!(
        (text.as_str(), data),
        ("stopped agent 2\n", json!({ "stopped": [2] }))
    );
    assert!(silent.stop_asked());
    // Nor can it be stopped once the file that names its session is gone.
    for file in fs::read_dir(scratch.list()).unwrap() {
        let path = file.unwrap().path();
        let name = path.file_name().unwrap().to_str().unwrap().to_owned();
        if name.starts_with("2.") && name.ends_with(".agent") {
            fs::remove_file(path).unwrap();
        }
    }
    let error = halt(&scratch.halt(None)).unwrap_err();
    let said = "not stopped: agent 2 (nothing is known of it but its number). The stop key still \
                stops it. Stopped: 1";
    assert_eq!(error.message, said);
    assert!(known.stop_asked());
}

/// The rights of what is at `path`, for others than the person.
#[cfg(unix)]
fn for_others(path: &std::path::Path) -> u32 {
    std::os::unix::fs::MetadataExt::mode(&fs::metadata(path).unwrap()) & 0o077
}

#[cfg(unix)]
#[test]
fn the_list_is_for_the_person_alone() {
    let scratch = Scratch::new("rights");
    let agent = scratch.agent("a", Mode::Background, Desktop::Own);
    agent
        .claim(
            None,
            WindowHandle(103),
            &mut |_| Ok(Vec::new()),
            &mut |_| MadeBy::Unknown,
        )
        .unwrap();
    halt(&scratch.halt(None)).unwrap();
    assert_eq!(for_others(&scratch.list()), 0);
    let files = fs::read_dir(scratch.list()).unwrap();
    let files: Vec<PathBuf> = files.map(|file| file.unwrap().path()).collect();
    // Its lock, token, entry and stop, the window's two files and the door.
    assert_eq!(files.len(), 7, "{files:?}");
    for file in files {
        assert_eq!(for_others(&file), 0, "{}", file.display());
    }
    // One that others can write to is no list, for agents and for the person.
    let rights: fs::Permissions = std::os::unix::fs::PermissionsExt::from_mode(0o770);
    fs::set_permissions(scratch.list(), rights).unwrap();
    let late = seat(&scratch.config(), "b", Mode::Background, Desktop::Own).unwrap();
    let error = late.working().unwrap_err();
    assert!(
        error.message.contains("others can write to the folder"),
        "{error}"
    );
    let error = halt(&scratch.halt(None)).unwrap_err();
    assert_eq!(error.code, ErrorCode::Refused);
}

/// What `offhand stop` and `offhand agents` read of a config file with an
/// error is the folder of the agents. The person stops them all the same.
#[test]
fn a_config_file_with_an_error_does_not_keep_the_person_from_a_stop() {
    let scratch = Scratch::new("error");
    let agent = scratch.agent("a", Mode::Background, Desktop::Own);
    let text = fs::read_to_string(scratch.file()).unwrap();
    fs::write(scratch.file(), format!("{text}[limits]\nbatch_lines = 0\n")).unwrap();
    let said = format!(
        "the config file has an error, and only agents.folder was read from it: {}: \
         limits.batch_lines must be at least 1",
        scratch.file().display()
    );
    let (_, data) = scratch.show();
    assert_eq!(data["agents"][0]["client"], "a");
    assert_eq!(data["warning"], said.as_str());
    let (text, data) = halt(&scratch.halt(None)).unwrap();
    assert_eq!(text, "stopped agent 1 \"a\"\n");
    assert_eq!(data, json!({ "stopped": [1], "warning": said }));
    assert!(agent.stop_asked());
}

#[test]
fn a_config_file_that_cannot_be_read_leaves_the_default_folder() {
    let scratch = Scratch::new("unread");
    fs::write(scratch.file(), "x = = 1\n").unwrap();
    // Nobody in the default folder may mean the wrong folder, so it is not
    // said that nobody is at work.
    let said = format!(
        "the config file has an error, so this is the list in the default folder, {}; for \
         agents with another agents.folder give --config a file that names it ({}: line 1, \
         column 5, at `x = = 1`: extra `=`, expected nothing)",
        shared_folder().unwrap().join("agents").display(),
        scratch.file().display(),
    );
    let error = halt(&scratch.halt(None)).unwrap_err();
    assert_eq!(error.code, ErrorCode::InvalidConfig);
    assert_eq!(error.message, format!("no agent was found, but {said}"));
    let config = Some(scratch.file());
    let error = show(&ListArgs { config, json: true }).unwrap_err();
    assert_eq!(error.message, format!("no agent was found, but {said}"));
    let error = halt(&scratch.halt(Some(1))).unwrap_err();
    assert_eq!(error.code, ErrorCode::InvalidArgs);
    assert!(error.message.ends_with(&said), "{error}");

    let mut config = Config::default();
    config.agents.settle(shared_folder().as_deref());
    let agent = seat(&config, "b", Mode::Background, Desktop::Own).unwrap();
    agent.listed().unwrap();
    assert_eq!(scratch.show().1["warning"], said.as_str());
    let (_, data) = halt(&scratch.halt(None)).unwrap();
    assert_eq!(data, json!({ "stopped": [1], "warning": said }));
    assert!(agent.stop_asked());

    // A file that is not there is a mistake in the command.
    fs::remove_file(scratch.file()).unwrap();
    let error = halt(&scratch.halt(None)).unwrap_err();
    assert_eq!(error.code, ErrorCode::InvalidConfig);
    assert!(
        error
            .message
            .starts_with(&scratch.file().display().to_string())
    );
}
