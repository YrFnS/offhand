//! Claude Code as the harness: what its program is started with.

use std::ffi::OsStr;
use std::path::Path;
use std::process::Command;

use offhand_core::brain::Turn;

use super::claude::command as claude;

#[test]
fn claude_is_given_the_rules_as_an_argument_and_nothing_else_of_the_turn() {
    let turn = Turn {
        instructions: "RULES",
        task: "TASK-WORDS",
        earlier: "",
        answer: "ANSWER-WORDS",
        screen: "#1 field \"Name\"=\"SCREEN-WORDS\"\n",
        picture: None,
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
