//! A read-only server: what it lists, what it answers a tool it does not
//! offer, and that its session cannot act whatever mode was asked for.

use offhand_core::config::Config;
use offhand_core::modes::Mode;
use offhand_core::perception::Filter;
use offhand_core::platform::fake::FakePlatform;
use serde_json::{Value, json};

use super::holder::Holder;
use super::protocol::{INVALID_PARAMS, serve};
use super::test_client::{hello, modern, refused, request, text};
use super::{read_only, tools};
use crate::args::Pick;
use crate::test_desktop::{desktop, golden};

const REFUSAL: &str = "; this server is read-only and offers only observe and status";

/// A read-only holder that was asked for `mode`. No `observe` adds a
/// picture of its own accord, so a result is its text.
fn holder(mode: Mode) -> Holder {
    let mut config = Config::default();
    config.screenshot.few_elements = 0;
    Holder::new(mode, &config).unwrap().read_only()
}

/// Sends `messages`, one per line, to a new read-only server that was
/// asked for drive mode, and returns every line it wrote.
fn replies(platform: &mut FakePlatform, messages: &[Value]) -> Vec<Value> {
    let input: String = messages
        .iter()
        .map(|message| format!("{message}\n"))
        .collect();
    let mut output = Vec::new();
    serve(
        &mut input.as_bytes(),
        &mut output,
        Ok(platform),
        &mut holder(Mode::Drive),
    )
    .unwrap();
    String::from_utf8(output)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

fn call(id: u64, name: &str, arguments: Value) -> Value {
    request(
        id,
        "tools/call",
        json!({ "name": name, "arguments": arguments }),
    )
}

fn names(list: &Value) -> Vec<&str> {
    (list["tools"].as_array().unwrap().iter())
        .map(|tool| tool["name"].as_str().unwrap())
        .collect()
}

#[test]
fn the_tools_list_answer_is_a_contract() {
    let out = replies(
        &mut desktop(),
        &[hello(), request(1, "tools/list", json!({}))],
    );
    assert_eq!(
        format!("{:#}\n", out[1]["result"]),
        golden("mcp_tools_list_read_only.json")
    );
}

#[test]
fn both_revisions_list_observe_and_status_as_every_server_describes_them() {
    let out = replies(
        &mut desktop(),
        &[
            hello(),
            request(1, "tools/list", json!({})),
            modern(2, "tools/list", json!({})),
        ],
    );
    let full = tools::list();
    for reply in &out[1..] {
        let list = &reply["result"];
        assert_eq!(names(list), ["observe", "status"], "{reply}");
        for tool in list["tools"].as_array().unwrap() {
            assert!(full["tools"].as_array().unwrap().contains(tool), "{tool}");
        }
    }
    assert_eq!(out[2]["result"]["resultType"], "complete");
}

#[test]
fn a_tool_that_is_not_offered_is_answered_as_an_unknown_one() {
    let mut platform = desktop();
    let act = json!({ "snapshot": 1, "commands": "set #4 \"x\"\nclick #7" });
    let mut messages = vec![hello(), call(1, "observe", json!({ "app": "mail" }))];
    let left_out = ["act", "stop", "resume", "unpause", "open"];
    for name in left_out {
        let arguments = if name == "act" {
            act.clone()
        } else {
            json!({})
        };
        let params = json!({ "name": name, "arguments": arguments });
        messages.push(request(name, "tools/call", params.clone()));
        messages.push(modern(name, "tools/call", params));
    }
    messages.push(call(2, "status", json!({})));
    let out = replies(&mut platform, &messages);
    assert_eq!(out.len(), messages.len());
    assert_eq!(out[1]["result"]["isError"], false, "{}", out[1]);
    for (pair, name) in out[2..].as_chunks::<2>().0.iter().zip(left_out) {
        for reply in pair {
            assert_eq!(reply["id"], name);
            let message = refused(reply, INVALID_PARAMS);
            assert_eq!(message, format!("unknown tool `{name}`{REFUSAL}"));
        }
    }
    // `stop` stopped nothing, and nothing reached the desktop.
    let status = text(out.last().unwrap());
    assert!(status.ends_with("\nsnapshot 1\nrunning"), "{status}");
    assert!(platform.received().is_empty());
}

#[test]
fn a_server_that_is_not_read_only_says_nothing_of_it() {
    let mut platform = desktop();
    let mut holder = Holder::new(Mode::DryRun, &Config::default()).unwrap();
    let input = format!("{}\n{}\n", hello(), call(1, "open", json!({})));
    let mut output = Vec::new();
    serve(
        &mut input.as_bytes(),
        &mut output,
        Ok(&mut platform),
        &mut holder,
    )
    .unwrap();
    let output = String::from_utf8(output).unwrap();
    let reply: Value = serde_json::from_str(output.lines().nth(1).unwrap()).unwrap();
    assert_eq!(refused(&reply, INVALID_PARAMS), "unknown tool `open`");
    assert_eq!(names(&tools::offered(&holder)), names(&tools::list()));
    assert!(!holder.status().contains("read-only"));
}

#[test]
fn observe_and_status_answer_and_status_says_read_only() {
    let mut platform = desktop();
    let out = replies(
        &mut platform,
        &[
            hello(),
            call(1, "status", json!({})),
            call(2, "observe", json!({ "app": "mail" })),
            modern(3, "tools/call", json!({ "name": "status" })),
        ],
    );
    let mode = format!("mode dry-run on the person's desktop{REFUSAL}");
    assert_eq!(
        text(&out[1]),
        format!("{mode}\nwindow none\nsnapshot none\nrunning")
    );
    assert_eq!(out[2]["result"]["isError"], false, "{}", out[2]);
    assert!(text(&out[2]).starts_with("snapshot 1\nwindow 103 \"mail\" "));
    let status = text(&out[3]);
    assert!(
        status.starts_with(&format!("{mode}\nwindow 103 ")),
        "{status}"
    );
    assert!(status.ends_with("\nsnapshot 1\nrunning"), "{status}");
    assert!(platform.received().is_empty());
}

/// What holds if the dispatch ever lets a call through: the session of a
/// read-only holder is a dry run, in whatever mode the server was started.
#[test]
fn its_session_is_a_dry_run_whatever_mode_was_asked_for() {
    for asked in [Mode::DryRun, Mode::Background, Mode::Auto, Mode::Drive] {
        let mut platform = desktop();
        let mut holder = holder(asked);
        assert!(holder.is_read_only());
        assert_eq!(holder.mode(), Mode::DryRun);
        let mail = Pick::App("mail".to_owned());
        let (number, _, _) = holder
            .observe(&mut platform, &mail, &Filter::default())
            .unwrap();
        let lines = "set #4 \"x\"\nclick #7\ntype \"y\"\nkey enter";
        let result = holder.act(&mut platform, number, lines).unwrap();
        assert_eq!((result.done, result.dropped), (4, 0), "{asked:?}");
        assert!(result.stopped.is_none(), "{asked:?}");
        assert!(platform.received().is_empty(), "{asked:?}");
    }
}

/// The same for `open`, which needs no window: the session of a read-only
/// holder opens nothing and performs nothing, whatever mode was asked for.
#[test]
fn its_session_opens_nothing_and_performs_nothing() {
    for asked in [Mode::Drive, Mode::Auto, Mode::Background, Mode::DryRun] {
        let mut platform = desktop();
        // The machine has the app, so a session that acts would open it.
        platform.set_installed(&["Ledger"]);
        let mut holder = holder(asked);
        let mail = Pick::App("mail".to_owned());
        let (number, _, _) = holder
            .observe(&mut platform, &mail, &Filter::default())
            .unwrap();
        let lines = "open \"Ledger\"\nopen \"https://example.com\"\nset #4 \"x\"\nclick #7";
        let result = holder.act(&mut platform, number, lines).unwrap();
        assert!(platform.opened().is_empty(), "{asked:?}");
        assert!(platform.received().is_empty(), "{asked:?}");
        assert_eq!((result.done, result.dropped), (4, 0), "{asked:?}");
        assert!(result.stopped.is_none(), "{asked:?}");
    }
}

#[test]
fn the_note_names_every_tool_a_read_only_server_offers() {
    assert_eq!(read_only::note(true), REFUSAL);
    assert_eq!(read_only::note(false), "");
    let offered = read_only::only(tools::list());
    for name in names(&offered) {
        assert!(REFUSAL.contains(name), "{name}");
        assert!(read_only::offers(true, name), "{name}");
    }
    for name in names(&tools::list()) {
        assert!(read_only::offers(false, name), "{name}");
    }
}
