//! The one tool that does not end a run of Codex: a call of `exec` or
//! `wait` in a stream in which Codex said, before its turn, that they
//! fail closed. The streams are made of the lines Codex 0.179.0 printed.

use offhand_core::brain::ModelError;
use serde_json::json;

use super::codex_events::reply_of;
use super::codex_stream_tests::{CLOSES, OPENS, PRINTS, item, reply};
use super::harness_tests::{Folder, PATIENCE};

/// The lines of a call of the tool `tool`, as an item of the type `of`.
fn call(of: &str, tool: &str) -> [String; 2] {
    ["item.started", "item.completed"]
        .map(|kind| json!({ "type": kind, "item": { "id": "item_1", "type": of, "tool": tool } }))
        .map(|line| line.to_string())
}

/// What is read of `lines`.
fn read(lines: &[&str]) -> Result<String, ModelError> {
    reply_of(&lines.join("\n"))
}

/// True for a reply that failed because an item of the type `of` is a
/// tool.
fn is_tool(reply: &Result<String, ModelError>, of: &str) -> bool {
    let wanted = format!("it started an item of the type `{of}`, and was ended");
    matches!(reply, Err(ModelError::Final(why)) if why.contains(&wanted))
}

#[test]
fn calls_of_exec_and_wait_are_passed_over_once_codex_has_said_they_fail_closed() {
    let folder = Folder::new("codex-inert");
    let [exec, wait] = ["exec", "wait"].map(|tool| call("tool_call", tool));
    let answer = item("item.completed", "agent_message", "open \"Character Map\"");
    // What 0.179.0 printed for a turn whose model called `exec` twice and
    // then answered, with a call of `wait` among them, and a call whose
    // start came after the answer, as one did.
    let lines = [
        OPENS[0], OPENS[1], OPENS[2], &exec[0], &exec[1], &wait[0], &wait[1], &exec[0], &exec[1],
        &answer, &exec[0], CLOSES,
    ];
    let wanted = Ok("open \"Character Map\"".to_owned());
    assert_eq!(read(&lines), wanted);
    // And as a program prints it.
    let none = &mut || false;
    assert_eq!(reply(&folder, &lines, PRINTS, PATIENCE, none), wanted);

    // The same without the statement ends the run, at the first call.
    let lines = [OPENS[0], OPENS[2], &exec[0], &exec[1], &answer, CLOSES];
    assert!(is_tool(&read(&lines), "tool_call"));
    let ended = reply(&folder, &lines, PRINTS, PATIENCE, none);
    assert!(is_tool(&ended, "tool_call"), "{ended:?}");
    let lines = [OPENS[0], OPENS[2], &wait[1], &answer, CLOSES];
    assert!(is_tool(&read(&lines), "tool_call"));
}

#[test]
fn the_statement_counts_only_before_the_turn_and_only_in_codexs_own_words() {
    let exec = call("tool_call", "exec");
    let answer = item("item.completed", "agent_message", "click #1");
    // After the turn has started, and after the call.
    let late = [
        OPENS[0], OPENS[2], OPENS[1], &exec[0], &exec[1], &answer, CLOSES,
    ];
    assert!(is_tool(&read(&late), "tool_call"));
    let after = [
        OPENS[0], OPENS[2], &exec[0], OPENS[1], &exec[1], &answer, CLOSES,
    ];
    assert!(is_tool(&read(&after), "tool_call"));

    // Not as Codex 0.179.0 says it: other words, half its words, no
    // warning, not completed, and the words in the model's own message or
    // in an event that is no item.
    let said = "Code Mode is unavailable because code-mode host is disabled. Code mode will \
                fail closed; enable `features.code_mode_host`.";
    let warning = |kind: &str, of: &str, message: &str, severity: &str| {
        let item = json!({ "id": "item_0", "type": of, "message": message, "text": message,
            "severity": severity });
        json!({ "type": kind, "item": item }).to_string()
    };
    for other in [
        warning("item.completed", "error", "Code mode is off.", "warning"),
        warning(
            "item.completed",
            "error",
            "code-mode host is disabled.",
            "warning",
        ),
        warning(
            "item.completed",
            "error",
            "Code mode will fail closed.",
            "warning",
        ),
        warning("item.completed", "error", said, "error"),
        warning("item.started", "error", said, "warning"),
        warning("item.completed", "reasoning", said, "warning"),
        warning("item.completed", "agent_message", said, "warning"),
        json!({ "type": "error", "message": said, "severity": "warning" }).to_string(),
    ] {
        let lines = [
            OPENS[0], &other, OPENS[2], &exec[0], &exec[1], &answer, CLOSES,
        ];
        assert!(is_tool(&read(&lines), "tool_call"), "{other}");
    }
    // As it says it, among other warnings.
    let model = warning(
        "item.completed",
        "error",
        "Model metadata not found.",
        "warning",
    );
    let said = warning("item.completed", "error", said, "warning");
    let lines = [
        OPENS[0], &said, &model, OPENS[2], &exec[0], &exec[1], &answer, CLOSES,
    ];
    assert_eq!(read(&lines), Ok("click #1".to_owned()));
}

#[test]
fn the_statement_lets_no_other_tool_through() {
    let answer = item("item.completed", "agent_message", "click #1");
    // A tool of another name, and a name that only looks like one of the
    // two.
    for tool in [
        "exec_command",
        "apply_patch",
        "local_shell",
        "exec ",
        "EXEC",
        "wait2",
        "",
    ] {
        for line in call("tool_call", tool) {
            let lines = [OPENS[0], OPENS[1], OPENS[2], &line, &answer, CLOSES];
            assert!(is_tool(&read(&lines), "tool_call"), "{tool}");
        }
    }
    let bare = json!({ "type": "item.started", "item": { "id": "item_1", "type": "tool_call" } });
    let lines = [OPENS[1], OPENS[2], &bare.to_string(), &answer, CLOSES];
    assert!(is_tool(&read(&lines), "tool_call"));
    // An item of another type, whatever tool it names.
    for of in [
        "mcp_tool_call",
        "web_search",
        "command_execution",
        "file_change",
        "telepathy",
    ] {
        for line in call(of, "exec") {
            let lines = [OPENS[0], OPENS[1], OPENS[2], &line, &answer, CLOSES];
            assert!(is_tool(&read(&lines), of), "{of}");
        }
    }
    // What 0.179.0 printed, with its host on, for a call of `exec` whose
    // JavaScript listed the resources of MCP servers.
    let nested = r#"{"type":"item.started","item":{"id":"item_2","type":"mcp_tool_call","server":"codex","tool":"list_mcp_resources","arguments":{},"result":null,"error":null,"status":"in_progress"}}"#;
    let exec = call("tool_call", "exec");
    let lines = [
        OPENS[1], OPENS[2], &exec[0], nested, &exec[1], &answer, CLOSES,
    ];
    assert!(is_tool(&read(&lines), "mcp_tool_call"));
    // A turn that failed, a line that is no event and an event offhand
    // does not know end the run as they do without the statement.
    for (line, why) in [
        (
            r#"{"type":"turn.failed","error":{"message":"x"}}"#,
            "answered with an error",
        ),
        ("click #1", "not an event"),
        (r#"{"type":"tool.started"}"#, "does not know"),
    ] {
        let ended = read(&[OPENS[1], OPENS[2], &exec[0], line, &answer, CLOSES]);
        assert!(
            matches!(&ended, Err(ModelError::Final(said)) if said.contains(why)),
            "{ended:?}"
        );
    }
}
