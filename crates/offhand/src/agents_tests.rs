//! `offhand agents` and `offhand stop`: what they print is a contract that
//! a program which shows the agents is built on.

use std::fs;
use std::path::PathBuf;

use offhand_core::agents::{Seat, State};
use offhand_core::config::Config;
use offhand_core::desktop::Desktop;
use offhand_core::error::ErrorCode;
use offhand_core::modes::Mode;
use offhand_core::perception::Bounds;
use offhand_core::platform::{Window, WindowHandle};
use serde_json::json;

use crate::agents::{halt, join, join_or_say, show};
use crate::args::{ListArgs, StopArgs};

/// A folder of the test's own, with a config file that puts the list in it.
pub struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        _ = fs::remove_dir_all(&self.0);
    }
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

    fn file(&self) -> PathBuf {
        self.0.join("config.toml")
    }

    fn list(&self) -> PathBuf {
        self.0.join("deep").join("agents")
    }

    pub fn config(&self) -> Config {
        Config::from_toml(&fs::read_to_string(self.file()).unwrap()).unwrap()
    }

    fn agent(&self, client: &str, mode: Mode, desktop: Desktop) -> Seat {
        join(&self.config(), client, mode, desktop).unwrap()
    }

    pub fn show(&self) -> (String, serde_json::Value) {
        let config = Some(self.file());
        show(&ListArgs { config, json: true }).unwrap()
    }

    pub fn halt(&self, number: Option<u32>) -> StopArgs {
        StopArgs {
            number,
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
    one.window(Some(&window("charmap", "Character Map")));
    one.working().unwrap();
    two.rests(State::Paused);
    let (text, mut data) = scratch.show();
    let process = std::process::id();
    for agent in data["agents"].as_array_mut().unwrap() {
        // Whole seconds since 1970.
        assert!(agent["started"].take().as_u64().unwrap() > 1_700_000_000);
    }
    let wanted = json!({ "agents": [
        {
            "number": 1, "process": process, "client": "claude-code", "mode": "background",
            "desktop": "own", "window": { "app": "charmap", "title": "Character Map" },
            "state": "working", "started": null,
        },
        {
            "number": 2, "process": process, "client": "run", "mode": "drive",
            "desktop": "person", "window": null, "state": "paused", "started": null,
        },
    ] });
    assert_eq!(data, wanted);
    let lines = format!(
        "1 \"claude-code\" working background own pid {process} window \"charmap\" \"Character \
         Map\"\n2 \"run\" paused drive person pid {process} window none\n"
    );
    assert_eq!(text, lines);
}

#[test]
fn a_hostile_name_or_title_stays_on_its_line() {
    let scratch = Scratch::new("hostile");
    let seat = scratch.agent("a\"\n9 \"b", Mode::Background, Desktop::Person);
    seat.window(Some(&window(
        "x\u{1b}[2J",
        "\u{202e}title\r\n9 \"c\" ready",
    )));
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
}

#[test]
fn a_folder_that_cannot_be_used_costs_a_command_its_place_and_nothing_else() {
    let scratch = Scratch::new("unusable");
    // A file where the folder should be made.
    fs::write(scratch.0.join("deep"), "").unwrap();
    let config = scratch.config();
    let joined = join_or_say(&config, "act", Mode::Background, Desktop::Person);
    assert!(joined.is_none());
    let error = join(&config, "act", Mode::Background, Desktop::Person).err();
    assert_eq!(error.unwrap().code, ErrorCode::Io);
    // A dry run is no agent anywhere.
    assert!(join_or_say(&config, "act", Mode::DryRun, Desktop::Person).is_none());
}
