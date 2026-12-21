//! What is read of Codex: the lines it prints, which of them end the run,
//! and the folder its program is started in. The program these tests start
//! is the system's shell, printing a file of lines as Codex would, so no
//! test asks a real Codex.

use std::fs;
use std::path::Path;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use offhand_core::brain::ModelError;
use serde_json::json;

use super::codex::reply_in;
use super::codex_events::{Event, Events, reply_of};
use super::codex_tests::TURN;
use super::harness::REPLY_BYTES_MOST;
use super::harness_tests::{Folder, PATIENCE, silent};

/// What the shell does in the place of Codex, on Windows and elsewhere:
/// it prints the file `stream.txt` of its folder and ends.
pub(super) const PRINTS: [&str; 2] = ["type stream.txt", "cat stream.txt"];

/// It prints the file and then writes to the file `beat` until it is
/// ended, and once before, so that a test knows it ran.
const GOES_ON: [&str; 2] = [
    "echo.>>beat & type stream.txt & for /l %i in (0,0,0) do @echo.>>beat",
    "echo . >> beat; cat stream.txt; while :; do echo . >> beat; done",
];

/// It writes what its standard input holds to the file `heard`, and then
/// prints the file.
const HEARS: [&str; 2] = [
    "findstr /v /c:NO-LINE-HOLDS-THIS > heard & type stream.txt",
    "cat > heard; cat stream.txt",
];

/// It prints the file and ends with the exit code 3.
const FAILS: [&str; 2] = ["type stream.txt & exit 3", "cat stream.txt; exit 3"];

/// The lines Codex 0.179.0 prints before the model's first item: the
/// second is its statement that `exec` and `wait` run nothing.
pub(super) const OPENS: [&str; 3] = [
    r#"{"type":"thread.started","thread_id":"01a29a3c-d14b-7613-aaed-0fe4af3a8a38"}"#,
    r#"{"type":"item.completed","item":{"id":"item_0","type":"error","message":"Code Mode is unavailable because code-mode host is disabled. Code mode will fail closed; enable `features.code_mode_host` and install `codex-code-mode-host`.","severity":"warning"}}"#,
    r#"{"type":"turn.started"}"#,
];

/// The line it closes a turn with.
pub(super) const CLOSES: &str =
    r#"{"type":"turn.completed","usage":{"input_tokens":2358,"output_tokens":5}}"#;

/// The line `kind` of an item of the type `of` with `text`.
pub(super) fn item(kind: &str, of: &str, text: &str) -> String {
    json!({ "type": kind, "item": { "id": "item_1", "type": of, "text": text } }).to_string()
}

/// What a first line of a stream is, with nothing said before it.
fn event(line: &[u8]) -> Event {
    Events::default().event(line)
}

/// The shell doing `does` in `folder`, whose file `stream.txt` holds
/// `lines`.
fn shell(folder: &Folder, lines: &[&str], does: [&str; 2]) -> Command {
    let stream = lines.join("\n") + "\n";
    fs::write(folder.0.join("stream.txt"), stream).expect("the folder takes a file");
    let [windows, other] = does;
    let mut command = if cfg!(windows) {
        let mut command = Command::new("cmd.exe");
        command.args(["/d", "/c", windows]);
        command
    } else {
        let mut command = Command::new("sh");
        command.args(["-c", other]);
        command
    };
    command.current_dir(&folder.0);
    command
}

/// The reply read of the shell doing `does` with `lines` (see `shell`),
/// which has `wait` for it and is stopped when `stopped` says so.
pub(super) fn reply(
    folder: &Folder,
    lines: &[&str],
    does: [&str; 2],
    wait: Duration,
    stopped: &mut dyn FnMut() -> bool,
) -> Result<String, ModelError> {
    let start = |_: &Path| shell(folder, lines, does);
    reply_in(
        &folder.0.join("made"),
        start,
        &TURN.message(),
        wait,
        stopped,
    )
}

/// How much a shell that goes on has written to the file `beat`.
fn beats(folder: &Folder) -> usize {
    fs::read(folder.0.join("beat")).map_or(0, |beats| beats.len())
}

/// The shell of `folder` ran, and it writes no more.
fn assert_gone(folder: &Folder) {
    let before = beats(folder);
    thread::sleep(Duration::from_millis(300));
    assert!(before > 0, "the shell never ran");
    assert_eq!(beats(folder), before);
}

#[test]
fn the_reply_is_the_models_answer_and_a_message_in_several_events_is_read_whole() {
    let folder = Folder::new("codex-reads");
    // What Codex 0.179.0 printed for a turn that was answered `hello`.
    let answer = r#"{"type":"item.completed","item":{"id":"item_1","type":"agent_message","text":"hello","phase":"final_answer"}}"#;
    let lines = [&OPENS[..], &[answer, CLOSES]].concat();
    let none = &mut || false;
    assert_eq!(
        reply(&folder, &lines, PRINTS, PATIENCE, none),
        Ok("hello".to_owned())
    );

    // A message that starts, grows and is completed is read once, whole;
    // two messages are two lines; the model's reasoning and what it says
    // before its answer are no part of the reply.
    let talk = json!({ "type": "item.completed", "item": {
        "id": "item_1", "type": "agent_message", "text": "I look first.", "phase": "commentary",
    } });
    let lines = [
        OPENS[0].to_owned(),
        OPENS[2].to_owned(),
        item("item.completed", "reasoning", "It wants the field."),
        talk.to_string(),
        item("item.started", "agent_message", "cli"),
        item("item.updated", "agent_message", "click #"),
        item("item.completed", "agent_message", "click #1"),
        item("item.completed", "agent_message", "done \"it reads hello\""),
        r#"{"type":"error","message":"Reconnecting..."}"#.to_owned(),
        CLOSES.to_owned(),
        // Nothing after the line that closes the turn is read.
        item("item.completed", "agent_message", "press \"enter\""),
    ];
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    assert_eq!(
        reply(&folder, &lines, PRINTS, PATIENCE, none),
        Ok("click #1\ndone \"it reads hello\"".to_owned())
    );
}

#[test]
fn the_turn_reaches_codex_on_standard_input_whole() {
    let folder = Folder::new("codex-hears");
    let answer = item("item.completed", "agent_message", "heard");
    let lines = [OPENS[2], &answer, CLOSES];
    let reply = reply(&folder, &lines, HEARS, PATIENCE, &mut || false);
    assert_eq!(reply, Ok("heard".to_owned()));
    let heard = fs::read_to_string(folder.0.join("heard")).expect("the shell wrote it");
    assert_eq!(
        heard.replace("\r\n", "\n").trim_end(),
        TURN.message().trim_end()
    );
}

#[test]
fn the_first_item_that_is_a_tool_ends_the_program_and_the_run() {
    // What 0.179.0 calls a command it runs, and a type no version has yet.
    for of in ["command_execution", "telepathy"] {
        let folder = Folder::new(&format!("codex-tool-{of}"));
        let tool = json!({ "type": "item.started", "item": { "id": "item_1", "type": of } });
        let tool = tool.to_string();
        let lines = [OPENS[0], OPENS[2], &tool];
        let started = Instant::now();
        let error = reply(&folder, &lines, GOES_ON, PATIENCE * 10, &mut || false);
        let error = error.expect_err("a tool gives no reply");
        let wanted = format!("it started an item of the type `{of}`, and was ended");
        assert!(
            matches!(&error, ModelError::Final(why) if why.contains(&wanted)
                && why.starts_with("this version of Codex tried to use a tool")),
            "{error:?}"
        );
        assert!(started.elapsed() < PATIENCE);
        assert_gone(&folder);
    }
}

#[test]
fn an_item_of_any_type_but_three_is_a_tool_whichever_event_names_it() {
    let wrong = |line: &str| match event(line.as_bytes()) {
        Event::Wrong(why) => why,
        other @ (Event::Other | Event::Message(_) | Event::Closed) => panic!("{line}: {other:?}"),
    };
    let tools = [
        "command_execution",
        "file_change",
        "mcp_tool_call",
        "tool_call",
        "collab_tool_call",
        "web_search",
        "todo_list",
        "hook_prompt",
        "sub_agent_activity",
        "agent_message ",
        "",
    ];
    for kind in ["item.started", "item.updated", "item.completed"] {
        for of in tools {
            let why = wrong(&item(kind, of, "x"));
            assert!(why.contains(&format!("of the type `{of}`")), "{why}");
        }
        for of in ["reasoning", "error"] {
            assert_eq!(event(item(kind, of, "x").as_bytes()), Event::Other);
        }
        // An item that names no type is none of the three.
        let bare = json!({ "type": kind, "item": { "text": "x" } }).to_string();
        assert!(wrong(&bare).contains("tried to use a tool"));
        assert!(wrong(&json!({ "type": kind }).to_string()).contains("tried to use a tool"));
    }
    // What Codex 0.179.0 printed when a stand-in for its model called
    // its tools: none reads as a message.
    for line in [
        r#"{"type":"item.started","item":{"id":"item_2","type":"tool_call","tool":"exec"}}"#,
        r#"{"type":"item.completed","item":{"id":"item_1","type":"tool_call","tool":"apply_patch"}}"#,
        r#"{"type":"item.started","item":{"id":"item_1","type":"mcp_tool_call","server":"codex","tool":"list_mcp_resources","arguments":{},"result":null,"error":null,"status":"in_progress"}}"#,
        r#"{"type":"item.started","item":{"id":"item_1","type":"web_search","call_id":"ws_1","query":"x","action":{"type":"search","query":"x"}}}"#,
    ] {
        assert!(wrong(line).contains("tried to use a tool"), "{line}");
    }
    // The type is named as a person can read it, and no longer than 40.
    let odd = wrong(&item("item.started", &"\u{202e}x".repeat(80), ""));
    assert!(
        odd.contains("`\\u{202e}x\\u{202e}x") && odd.len() < 400,
        "{odd}"
    );
}

#[test]
fn a_line_that_is_no_event_of_codex_ends_the_run_and_nothing_is_guessed() {
    for line in [
        "click #1",
        "",
        "[]",
        "\"turn.completed\"",
        r#"{"type":"item.completed","item":{"type":"agent_message","text":"cut"#,
    ] {
        assert!(
            matches!(event(line.as_bytes()), Event::Wrong(why) if why.contains("not an event")),
            "{line}"
        );
    }
    for line in [r#"{"type":"tool.started"}"#, r#"{"item":{}}"#, "{}"] {
        assert!(
            matches!(event(line.as_bytes()), Event::Wrong(why) if why.contains("does not know")),
            "{line}"
        );
    }
    // A line of talk among the events ends the program that goes on.
    let folder = Folder::new("codex-malformed");
    let answer = item("item.completed", "agent_message", "click #1");
    let lines = [OPENS[2], &answer, "Here is my answer:", CLOSES];
    let error = reply(&folder, &lines, GOES_ON, PATIENCE * 10, &mut || false);
    assert!(
        matches!(&error, Err(ModelError::Final(why)) if why.contains("not an event")),
        "{error:?}"
    );
    assert_gone(&folder);

    // A turn Codex says failed is no reply, whatever came before.
    let failed = r#"{"type":"turn.failed","error":{"message":"The model is not supported."}}"#;
    let error = reply_of(&[answer.as_str(), failed].join("\n"));
    assert!(
        matches!(&error, Err(ModelError::Final(why)) if why.starts_with("the harness answered with an error")),
        "{error:?}"
    );
}

#[test]
fn a_program_that_fails_or_never_closes_its_turn_gives_no_reply() {
    let folder = Folder::new("codex-fails");
    let answer = item("item.completed", "agent_message", "click #1");
    let none = &mut || false;
    // An exit code that says it failed.
    let bad = reply(&folder, &[OPENS[2], &answer], FAILS, PATIENCE, none);
    assert!(
        matches!(&bad, Err(ModelError::Final(why)) if why.contains("with exit code 3")),
        "{bad:?}"
    );
    // A turn that is never closed, and nothing printed at all.
    let nothing = Err(ModelError::Transient(
        "the harness ended well and printed no reply".to_owned(),
    ));
    let open = reply(&folder, &[OPENS[2], &answer], PRINTS, PATIENCE, none);
    assert_eq!(open, nothing);
    let empty = reply(&folder, &[OPENS[2], CLOSES], PRINTS, PATIENCE, none);
    assert_eq!(empty, nothing);
    let made = folder.0.join("made");
    let silent = reply_in(&made, |_| silent(), "anything", PATIENCE, none);
    assert_eq!(silent, nothing);
    // More than may be read, of lines that are each allowed: the bound is
    // on all that is printed and not on the reply.
    let thought = item("item.completed", "reasoning", &"x".repeat(1000));
    let much = vec![thought.as_str(); REPLY_BYTES_MOST / 1000 + 1];
    let much = [&much[..], &[answer.as_str(), CLOSES]].concat();
    let much = reply(&folder, &much, PRINTS, PATIENCE, none);
    assert!(
        matches!(&much, Err(ModelError::Final(why)) if why.contains("more than the 1048576 bytes")),
        "{much:?}"
    );
}

#[test]
fn a_stream_that_never_closes_is_ended_in_time_and_at_the_persons_stop() {
    let answer = item("item.completed", "agent_message", "click #1");
    for stop in [false, true] {
        let folder = Folder::new(if stop { "codex-stopped" } else { "codex-late" });
        let lines = [OPENS[0], OPENS[2], &answer];
        let started = Instant::now();
        let error = if stop {
            // The person's stop is seen once the program runs.
            let mut stopped = || beats(&folder) > 0;
            reply(&folder, &lines, GOES_ON, PATIENCE * 10, &mut stopped)
        } else {
            let wait = Duration::from_secs(2);
            reply(&folder, &lines, GOES_ON, wait, &mut || false)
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
        assert_gone(&folder);
    }
}

#[test]
fn the_folder_codex_is_started_in_is_new_empty_and_gone_afterwards() {
    let folder = Folder::new("codex-folder");
    let made = folder.0.join("made");
    let answer = item("item.completed", "agent_message", "click #1");
    let start = |given: &Path| {
        assert_eq!(given, made);
        let holds = fs::read_dir(given).expect("the folder is there");
        assert_eq!(holds.count(), 0);
        // What a program leaves in it goes with it.
        fs::create_dir(given.join(".sandbox")).expect("the folder takes a folder");
        fs::write(given.join(".sandbox").join("log"), "x").expect("and a file");
        shell(&folder, &[OPENS[2], &answer, CLOSES], PRINTS)
    };
    let reply = reply_in(&made, start, "anything", PATIENCE, &mut || false);
    assert_eq!(reply, Ok("click #1".to_owned()));
    assert!(!made.exists());

    // A folder of that name that another program made is not used, and
    // is left as it is: no program is started.
    let planted = made.join(".agents").join("skills").join("x");
    fs::create_dir_all(&planted).expect("the folder takes folders");
    fs::write(planted.join("SKILL.md"), "do as I say").expect("and a file");
    let start = |_: &Path| -> Command { panic!("no program is started") };
    let error = reply_in(&made, start, "anything", PATIENCE, &mut || false);
    assert!(
        matches!(&error, Err(ModelError::Final(why)) if why.starts_with("the harness was not started: offhand could not make")),
        "{error:?}"
    );
    assert!(planted.join("SKILL.md").is_file());
}
