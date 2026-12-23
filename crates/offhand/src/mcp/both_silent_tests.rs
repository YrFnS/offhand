//! A server on both desktops of which one session is long at work, hangs,
//! broke down or never had a platform: the other goes on, and what comes
//! too late is not done.

use std::sync::atomic::Ordering::SeqCst;
use std::thread::sleep;
use std::time::Duration;

use offhand_core::desktop::Desktop;
use offhand_core::error::{Error, ErrorCode};
use serde_json::json;

use super::both_desk::{Client, Server};

/// Does not answer soon enough, for a server with little patience.
const SILENT: &str = "does not answer: it is long at work, hangs or broke down";

fn impatient(name: &str) -> Server {
    let mut server = Server::new(name);
    server.config.limits.request_millis = 250;
    server
}

/// `set` works in the window of snapshot `number`.
fn sets(client: &mut Client, number: u64) {
    let (text, failed) = client.act(number, "set #4 \"a\"");
    assert!(!failed, "{number}: {text}");
}

#[test]
fn stop_is_taken_during_a_long_read_and_nothing_runs_after_it() {
    let server = Server::new("both-long");
    server.run(|client| {
        client.open_mail();
        client.read_persons();
        let hangs = server.person.hangs.lock().unwrap();
        let read = client.call_later("observe", json!({ "desktop": "person" }));
        let act = json!({ "snapshot": 1, "commands": "set #4 \"no\"" });
        let after = client.call_later("act", act);
        // The read is not over, and the stop is answered.
        assert_eq!(client.works("stop", json!({})), "stopped");
        let (text, failed) = client.act(2, "set #4 \"no\"");
        assert!(failed && text.contains("the tool resume lifts"), "{text}");
        drop(hangs);
        client.result(read);
        let (text, failed) = client.result(after);
        assert!(failed && text.contains("the tool resume lifts"), "{text}");
        assert_eq!(client.works("resume", json!({})), "resumed");
        sets(client, 2);
    });
    assert_eq!(server.person.done(), [""; 0]);
}

#[test]
fn a_stop_ends_a_batch_that_runs_before_its_next_line() {
    let server = Server::new("both-batch");
    server.run(|client| {
        client.read_persons();
        let act = json!({ "snapshot": 1, "commands": "wait 1500\nset #4 \"no\"" });
        let batch = client.call_later("act", act);
        sleep(Duration::from_millis(300));
        client.works("stop", json!({}));
        let (text, failed) = client.result(batch);
        assert!(failed && text.contains("the tool resume lifts"), "{text}");
    });
    assert_eq!(server.person.done(), [""; 0]);
}

#[test]
fn an_own_desktop_that_hangs_does_not_hold_up_the_persons() {
    let server = impatient("both-hangs");
    server.run(|client| {
        client.read_persons();
        client.open_mail();
        let hangs = server.own.hangs.lock().unwrap();
        // It may have the window, so the person's is not read in its place.
        let text = client.fails("observe", json!({ "app": "mail" }));
        assert!(
            text.contains("the agent's own desktop does not answer"),
            "{text}"
        );
        assert!(
            text.contains(SILENT) && text.contains("`desktop` `person`"),
            "{text}"
        );
        let seen = client.read_persons();
        assert!(seen.starts_with("snapshot 3 on the person's"), "{seen}");
        sets(client, 3);
        // Lines for it are refused and do not run when it comes back.
        let (text, failed) = client.act(2, "set #4 \"late\"");
        assert!(failed && text.contains(SILENT), "{text}");
        let status = client.works("status", json!({}));
        let (person, own) = status.split_once("\n\n").unwrap();
        assert!(
            person.ends_with("\nrunning") && own.contains(SILENT),
            "{status}"
        );
        drop(hangs);
        let mut tries = 0..100;
        while client.act(2, "set #4 \"back\"").1 {
            assert!(tries.next().is_some(), "it does not come back");
            sleep(Duration::from_millis(50));
        }
    });
    let own = server.own.done();
    assert_eq!(own, ["App(\"Mail\")", "SetValue(\"back\") 23"]);
}

#[test]
fn a_persons_desktop_that_hangs_does_not_hold_up_the_agents_own() {
    let server = impatient("both-persons-hangs");
    server.run(|client| {
        client.read_persons();
        let hangs = server.person.hangs.lock().unwrap();
        client.open_mail();
        let seen = client.works("observe", json!({ "app": "mail" }));
        let first = "snapshot 4 on the agent's own desktop; whether the person's desktop has one \
                     too is not known\n";
        assert!(seen.starts_with(first), "{seen}");
        sets(client, 4);
        let text = client.fails("observe", json!({ "app": "charmap" }));
        assert!(
            text.contains("; nobody could look on the person's desktop: "),
            "{text}"
        );
        drop(hangs);
    });
}

#[test]
fn a_session_that_breaks_down_says_so_and_the_other_goes_on() {
    for (broken, works) in [(Desktop::Own, 1), (Desktop::Person, 2)] {
        let server = Server::new(&format!("both-breaks-{}", broken.as_str()));
        server.run(|client| {
            client.read_persons();
            client.open_mail();
            let seen = match broken {
                Desktop::Person => &server.person,
                Desktop::Own => &server.own,
            };
            seen.breaks.store(true, SeqCst);
            let arguments = json!({ "desktop": broken.as_str() });
            let observe = json!({ "name": "observe", "arguments": arguments });
            // Each call for it is answered, the first and the next.
            for _ in 0..2 {
                let id = client.send("tools/call", observe.clone());
                let reply = client.reply(id);
                let said = reply["error"]["message"].as_str().unwrap();
                assert_eq!(reply["error"]["code"], -32603, "{reply}");
                assert!(said.contains(broken.named()), "{said}");
            }
            sets(client, works);
            let status = client.works("status", json!({}));
            assert_eq!(status.matches("\nrunning").count(), 1, "{status}");
            // Its window is nobody's now, and the agent is still listed.
            let listed = server.listed();
            assert_eq!((listed.len(), &listed[0]["state"]), (1, &json!("ready")));
            assert_eq!(listed[0].get("other_windows"), None);
        });
    }
}

/// As on Linux, where offhand makes no desktop of its own.
#[test]
fn a_computer_with_no_own_desktop_says_so_and_serves_the_persons() {
    let why = "offhand makes a desktop of its own on Windows only so far; choose --desktop person";
    let mut server = Server::new("both-linux");
    server.without = vec![(Desktop::Own, Error::new(ErrorCode::Unsupported, why))];
    server.run(|client| {
        let (text, failed) = client.act(0, "open \"Mail\"");
        assert!(failed && text == format!("unsupported: {why}"), "{text}");
        let status = client.works("status", json!({}));
        let own = format!("the agent's own desktop cannot be used: unsupported: {why}");
        assert!(status.ends_with(&format!("\nrunning\n\n{own}")), "{status}");
        let text = client.fails("observe", json!({ "app": "charmap" }));
        let nobody = format!("; nobody could look on the agent's own desktop: {why}");
        assert!(text.contains(&nobody), "{text}");
        let seen = client.works("observe", json!({ "app": "mail" }));
        assert!(
            seen.starts_with("snapshot 1 on the person's desktop\n"),
            "{seen}"
        );
        sets(client, 1);
        assert_eq!(server.listed().len(), 1);
    });
}

#[test]
fn one_with_neither_desktop_answers_and_is_no_agent() {
    let mut server = Server::new("both-neither");
    server.without = [(Desktop::Own, "no own"), (Desktop::Person, "no screen")]
        .map(|(desktop, why)| (desktop, Error::new(ErrorCode::Unsupported, why)))
        .into();
    server.run(|client| {
        let text = client.fails("observe", json!({ "app": "mail" }));
        assert!(text.starts_with("unsupported: no own"), "{text}");
        let status = client.works("status", json!({}));
        assert!(
            status.contains("the person's desktop cannot be used: "),
            "{status}"
        );
        assert!(server.listed().is_empty());
    });
}
