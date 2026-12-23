//! The caller's own stop on a server on both desktops: it holds from the
//! moment it is read, and no call from before it goes on after a `resume`.

use std::sync::atomic::Ordering::SeqCst;
use std::thread::sleep;
use std::time::{Duration, Instant};

use serde_json::json;

use super::both_desk::{Client, Seen, Server};

/// What a line of a call from before the stop answers after a `resume`.
const TOO_LATE: &str = "refused: the session was stopped after this call was sent";

fn pause(millis: u64) {
    sleep(Duration::from_millis(millis));
}

/// How many fields were set there.
fn sets(seen: &Seen) -> usize {
    let done = seen.done();
    done.iter()
        .filter(|done| done.starts_with("SetValue"))
        .count()
}

/// `stop` and `resume`, the second sent before the first is answered.
fn stops_and_resumes(client: &mut Client) {
    let stop = client.call_later("stop", json!({}));
    let resume = client.call_later("resume", json!({}));
    assert_eq!(client.result(stop), ("stopped".to_owned(), false));
    assert_eq!(client.result(resume), ("resumed".to_owned(), false));
}

#[test]
fn the_list_of_agents_says_that_a_stop_holds_and_that_it_is_lifted() {
    let server = Server::new("both-stop-list");
    let reads = |state: &str| {
        let until = Instant::now() + Duration::from_secs(10);
        while server.listed()[0]["state"] != state {
            assert!(Instant::now() < until, "{:?}", server.listed());
            pause(10);
        }
    };
    server.run(|client| {
        client.open_mail();
        client.read_persons();
        reads("ready");
        let act = json!({ "snapshot": 2, "commands": "wait 9000" });
        let batch = client.call_later("act", act);
        reads("working");
        client.works("stop", json!({}));
        client.result(batch);
        reads("paused");
        client.works("resume", json!({}));
        reads("ready");
    });
}

/// Each of these waits for the session that is at work.
#[test]
fn a_stop_ends_the_batch_whatever_the_server_waits_for() {
    for (waits, arguments) in [
        ("status", json!({})),
        ("observe", json!({ "app": "mail" })),
        ("observe", json!({ "window": 103 })),
    ] {
        let server = Server::new(&format!("both-stop-{waits}-{}", arguments["window"]));
        server.run(|client| {
            client.open_mail();
            let lines = "wait 200\nset #4 \"x\"\n".repeat(20);
            let act = json!({ "snapshot": 2, "commands": lines });
            let batch = client.call_later("act", act);
            pause(300);
            let waits = client.call_later(waits, arguments);
            pause(100);
            assert_eq!(client.works("stop", json!({})), "stopped");
            let ran = sets(&server.own);
            let (text, failed) = client.result(batch);
            assert!(failed && text.contains("the tool resume lifts"), "{text}");
            // The line that ran when the stop came, and none after it.
            assert!(sets(&server.own) <= ran + 1, "{:?}", server.own.done());
            client.result(waits);
        });
        assert!(sets(&server.own) < 20, "{:?}", server.own.done());
    }
}

#[test]
fn a_stop_that_is_no_valid_call_halts_nothing() {
    let server = Server::new("both-no-stop");
    server.serve(|client| {
        // Before the handshake.
        let (text, _) = client.call("stop", json!({}));
        assert!(text.contains("send `initialize` first"), "{text}");
        client.greet();
        client.open_mail();
        let act = json!({ "snapshot": 2, "commands": "wait 500\nset #4 \"a\"" });
        let batch = client.call_later("act", act);
        let text = client.fails("stop", json!({ "now": true }));
        assert!(text.contains("unknown argument `now`"), "{text}");
        let old = json!({ "io.modelcontextprotocol/protocolVersion": "2020-01-01" });
        let id = client.send("tools/call", json!({ "name": "stop", "_meta": old }));
        let reply = client.reply(id);
        assert_eq!(reply["error"]["code"], -32022, "{reply}");
        let (text, failed) = client.result(batch);
        assert!(!failed, "{text}");
        let status = client.works("status", json!({}));
        assert_eq!(status.matches("\nrunning").count(), 2, "{status}");
    });
    assert_eq!(sets(&server.own), 1);
}

#[test]
fn a_batch_that_waits_when_a_stop_comes_does_not_go_on_after_a_resume() {
    let server = Server::new("both-revive-wait");
    server.run(|client| {
        client.read_persons();
        let act = json!({ "snapshot": 1, "commands": "wait 800\nset #4 \"old\"" });
        let batch = client.call_later("act", act);
        pause(200);
        stops_and_resumes(client);
        let (text, failed) = client.result(batch);
        // It may look in the moment between the two.
        assert!(failed && text.contains("refused: the session "), "{text}");
        assert_eq!(server.person.done(), [""; 0]);
        let status = client.works("status", json!({}));
        assert_eq!(status.matches("\nrunning").count(), 2, "{status}");
        assert!(!status.contains("was stopped"), "{status}");
        // What is sent from then on runs.
        let (text, failed) = client.act(1, "set #4 \"new\"");
        assert!(!failed, "{text}");
    });
    assert_eq!(server.person.done(), ["SetValue(\"new\") 4"]);
}

#[test]
fn a_yes_to_a_question_from_before_a_stop_counts_for_nothing() {
    let server = Server::new("both-revive-yes");
    server.person.yes.store(true, SeqCst);
    server.run(|client| {
        client.read_persons();
        let asks = server.person.asks.lock().unwrap();
        let act = json!({ "snapshot": 1, "commands": "click #2" });
        let batch = client.call_later("act", act);
        while server.person.done().is_empty() {
            pause(10);
        }
        stops_and_resumes(client);
        drop(asks);
        let (text, failed) = client.result(batch);
        assert!(failed && text.contains(TOO_LATE), "{text}");
        assert_eq!(server.person.done().len(), 1, "only the question");
        // The same line, sent again, is asked about again.
        assert!(!client.act(1, "click #2").1);
    });
    let done = server.person.done();
    assert!(done[1].starts_with("asked ") && done[2] == "Press 2");
    assert_eq!(done.len(), 3, "{done:?}");
}

#[test]
fn a_call_that_waits_its_turn_when_a_stop_comes_never_runs() {
    let server = Server::new("both-revive-turn");
    server.run(|client| {
        client.read_persons();
        let hangs = server.person.hangs.lock().unwrap();
        server.person.reads.store(false, SeqCst);
        let read = client.call_later("observe", json!({ "desktop": "person" }));
        while !server.person.reads.load(SeqCst) {
            pause(10);
        }
        let act = json!({ "snapshot": 3, "commands": "set #4 \"old\"" });
        let before = client.call_later("act", act.clone());
        let stop = client.call_later("stop", json!({}));
        // While the stop holds.
        let within = client.call_later("act", act);
        let resume = client.call_later("resume", json!({}));
        let text = client.result(within).0;
        assert!(text.contains("the tool resume lifts"), "{text}");
        assert!(!client.result(stop).1 && !client.result(resume).1);
        drop(hangs);
        client.result(read);
        let (text, failed) = client.result(before);
        assert!(failed && text.contains(TOO_LATE), "{text}");
        assert_eq!(server.person.done(), [""; 0]);
        assert!(!client.act(3, "set #4 \"new\"").1);
    });
    assert_eq!(server.person.done(), ["SetValue(\"new\") 4"]);
}
