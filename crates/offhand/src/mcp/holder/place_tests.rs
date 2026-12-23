//! The server's session as one agent of several: what the list and
//! `status` say of it, a stop from outside, and a window another works.

use offhand_core::agents::Seat;
use offhand_core::config::Config;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::modes::Mode;
use offhand_core::perception::Filter;
use offhand_core::platform::WindowHandle;
use serde_json::{Value, json};

use super::Holder;
use crate::agents::{halt, seat};
use crate::agents_tests::Scratch;
use crate::args::Pick;
use crate::mcp::protocol::serve;
use crate::mcp::test_client::{BACKGROUND, act, hello, modern, observe_mail, request, text};
use crate::test_desktop::desktop;

const OUTSIDE: &str = "the person stopped this session from outside, with `offhand stop`; no tool \
                       lifts that stop, and only restarting the server continues";

/// A server's session that is one more agent of `scratch`.
fn agent(scratch: &Scratch) -> Holder {
    agent_with(&scratch.config())
}

fn agent_with(config: &Config) -> Holder {
    let holder = Holder::new(BACKGROUND, config).unwrap();
    let seat = seat(config, "mcp", BACKGROUND, holder.desktop());
    assert!(seat.as_ref().unwrap().listed().is_ok());
    holder.placed(seat)
}

/// What the only agent of `scratch` is, in the JSON of `offhand agents`.
fn only(scratch: &Scratch) -> Value {
    let mut data = scratch.show().1;
    assert_eq!(data["agents"].as_array().unwrap().len(), 1, "{data}");
    data["agents"][0].take()
}

/// Sends `messages` to the server of `holder` and returns its replies.
fn exchange(holder: &mut Holder, messages: &[Value]) -> Vec<Value> {
    let lines: Vec<String> = messages.iter().map(Value::to_string).collect();
    let (input, mut output) = (lines.join("\n"), Vec::new());
    serve(
        &mut input.as_bytes(),
        &mut output,
        Ok(&mut desktop()),
        holder,
    )
    .unwrap();
    let output = String::from_utf8(output).unwrap();
    let replies = output.lines().map(serde_json::from_str);
    replies.map(Result::unwrap).collect()
}

fn call(id: u64, (name, arguments): (&str, Value)) -> Value {
    request(
        id,
        "tools/call",
        json!({ "name": name, "arguments": arguments }),
    )
}

#[test]
fn status_gives_the_number_or_says_that_there_is_none() {
    let scratch = Scratch::new("status");
    let (first, second) = (agent(&scratch), agent(&scratch));
    let head = "mode background on the person's desktop\nwindow none\nsnapshot none\n";
    assert_eq!(first.status(), format!("{head}agent 1\nrunning"));
    assert_eq!(second.status(), format!("{head}agent 2\nrunning"));
    let alone = Holder::new(BACKGROUND, &Config::default()).unwrap();
    let seat = Seat::new("mcp", BACKGROUND, alone.desktop(), || {
        Err(Error::new(ErrorCode::Io, "making the folder x: no\naccess"))
    });
    assert_eq!(
        alone.placed(Some(seat)).status(),
        format!(
            "{head}not in the list of agents, so act runs no line that acts; the next such act \
             tries again (making the folder x: no\\u{{a}}access)\nrunning"
        )
    );
    // One that acts on nothing is no agent, and says nothing of it.
    let dry = Holder::new(Mode::DryRun, &Config::default()).unwrap();
    assert!(dry.status().ends_with("snapshot none\nrunning"));
}

#[test]
fn an_act_without_a_place_is_refused_and_the_next_one_finds_it() {
    let scratch = Scratch::new("late");
    let open = scratch.shut();
    let config = scratch.config();
    let holder = Holder::new(BACKGROUND, &config).unwrap();
    let seat = seat(&config, "mcp", BACKGROUND, holder.desktop());
    let mut holder = holder.placed(seat);
    let click = || call(2, act(1, "click #7"));
    let replies = exchange(&mut holder, &[hello(), call(1, observe_mail()), click()]);
    assert_eq!(replies[1]["result"]["isError"], false);
    let refused = "refused: nothing was run, since this session is not in the list of agents: ";
    assert!(
        text(&replies[2]).starts_with(refused),
        "{}",
        text(&replies[2])
    );
    open();
    // It has its window still, and what the client called itself.
    let status = call(3, ("status", json!({})));
    let replies = exchange(&mut holder, &[hello(), click(), status]);
    assert_eq!(replies[1]["result"]["isError"], false, "{}", replies[1]);
    assert!(text(&replies[2]).ends_with("\nagent 1\nrunning"));
    let listed = only(&scratch);
    assert_eq!(
        (&listed["client"], &listed["window"]["app"]),
        (&json!("test"), &json!("mail"))
    );
}

#[test]
fn the_list_has_the_clients_own_name_from_either_kind_of_revision() {
    let scratch = Scratch::new("client");
    let mut holder = agent(&scratch);
    assert_eq!(only(&scratch)["client"], "mcp");
    exchange(&mut holder, &[hello()]);
    assert_eq!(only(&scratch)["client"], "test");
    let mut other = modern(1, "tools/list", json!({}));
    other["params"]["_meta"]["io.modelcontextprotocol/clientInfo"]["name"] = json!("other");
    exchange(&mut holder, &[other]);
    assert_eq!(only(&scratch)["client"], "other");
}

#[test]
fn the_list_follows_the_session() {
    let scratch = Scratch::new("follows");
    let mut holder = agent(&scratch);
    let state = |of: &Value| of["state"].as_str().unwrap().to_owned();
    exchange(&mut holder, &[hello(), call(1, observe_mail())]);
    let seen = only(&scratch);
    assert_eq!(
        (state(&seen), &seen["window"]["app"]),
        ("ready".to_owned(), &json!("mail"))
    );
    // The caller's own stop is one it lifts itself.
    exchange(&mut holder, &[hello(), call(1, ("stop", json!({})))]);
    assert_eq!(state(&only(&scratch)), "paused");
    exchange(&mut holder, &[hello(), call(1, ("resume", json!({})))]);
    assert_eq!(state(&only(&scratch)), "ready");
    drop(holder);
    assert_eq!(scratch.show().1, json!({ "agents": [] }));
}

#[test]
fn a_stop_from_outside_refuses_the_next_call_and_no_tool_lifts_it() {
    let scratch = Scratch::new("outside");
    let mut holder = agent(&scratch);
    exchange(&mut holder, &[hello(), call(1, observe_mail())]);
    halt(&scratch.halt(Some(1))).unwrap();
    let nothing = || json!({});
    let replies = exchange(
        &mut holder,
        &[
            hello(),
            call(1, act(1, "click #7")),
            call(2, observe_mail()),
            call(3, ("resume", nothing())),
            call(4, ("unpause", nothing())),
            // Its own stop, lifted again, changes nothing of the person's.
            call(5, ("stop", nothing())),
            call(6, ("resume", nothing())),
            call(7, act(1, "click #7")),
            call(8, ("status", nothing())),
        ],
    );
    for id in [1, 2, 3, 4, 6, 7] {
        assert_eq!(
            text(&replies[id]),
            format!("refused: {OUTSIDE}"),
            "call {id}"
        );
        assert_eq!(replies[id]["result"]["isError"], true);
    }
    let said = text(&replies[8]);
    let end = "\nagent 1\nstopped by the person from outside, with `offhand stop`; only \
               restarting the server continues";
    assert!(said.ends_with(end), "{said}");
    assert_eq!(only(&scratch)["state"], "stopped");
}

#[test]
fn a_session_kept_off_its_window_may_choose_another_and_then_no_more() {
    let scratch = Scratch::new("kept-off");
    let (mut one, mut two) = (desktop(), desktop());
    let mut config = scratch.config();
    config.limits.session_windows = 1;
    let (mut first, mut second) = (agent(&scratch), agent_with(&config));
    let (all, mail) = (Filter::default(), Pick::App("mail".to_owned()));
    let notes = Pick::Handle(WindowHandle(101));
    let (seen, ..) = first.observe(&mut one, &mail, &all).unwrap();
    first.act(&mut one, seen, "click #7").unwrap();
    let (seen, ..) = second.observe(&mut two, &mail, &all).unwrap();
    let error = second.act(&mut two, seen, "wait 1\nclick #7").unwrap_err();
    assert_eq!(error.code, ErrorCode::Refused);
    let said = "is being worked by agent 1 (mcp); nothing was run. It is free once agent 1 ends \
                or the person stops it; a session that can choose its window may work another";
    assert!(
        error.message.starts_with("the window 103 \"mail\" "),
        "{error}"
    );
    assert!(error.message.ends_with(said), "{error}");
    assert!(two.received().is_empty());
    // Numbers go on, so no snapshot of the first window passes for one of
    // the next.
    let (next, text, _) = second.observe(&mut two, &notes, &all).unwrap();
    assert!(
        next > seen && text.starts_with("window 101 "),
        "{next} {text}"
    );
    second.act(&mut two, next, "focus #1").unwrap();
    let error = second.observe(&mut two, &mail, &all);
    let error = error.unwrap_err().message;
    assert!(
        error.starts_with("this session is bound to the window 101 "),
        "{error}"
    );
}
