//! A server on both desktops after an `open` whose app shows no window yet,
//! and which desktop a call is for that names no window.

use std::sync::atomic::Ordering::SeqCst;
use std::thread::sleep;
use std::time::Duration;

use offhand_core::modes::Mode;
use serde_json::json;

use super::both_desk::{Client, Server};

/// Opens the app that shows no window, against `snapshot`. The person has
/// two windows of it.
fn opens_slowly(client: &mut Client, snapshot: u64) {
    let (text, failed) = client.act(snapshot, "open \"Notepad\"");
    assert!(!failed && text.starts_with("ran 1 line"), "{text}");
}

const STARTS: &str = "; what `open` started on the agent's own desktop has no window there now. \
                      It may still be starting: observe again, or with `desktop` `person` to \
                      read the person's desktop";

#[test]
fn after_an_open_a_call_that_names_no_window_is_not_for_the_persons() {
    let server = Server::new("both-slow");
    server.run(|client| {
        opens_slowly(client, 0);
        let text = client.fails("observe", json!({}));
        assert!(text.contains(STARTS), "{text}");
        assert!(!text.contains("starts empty"), "{text}");
        let status = client.works("status", json!({}));
        assert_eq!(status.matches("\nwindow none\n").count(), 2, "{status}");
        // So the person's side is still free for the window that is named.
        client.works("observe", json!({ "window": 101 }));
        // The same after an `open` when that side has its window, however
        // often it is asked, and what the answer names leads out of it.
        opens_slowly(client, 0);
        for _ in 0..3 {
            let text = client.fails("observe", json!({}));
            assert!(text.contains(STARTS), "{text}");
        }
        let seen = client.works("observe", json!({ "desktop": "person" }));
        assert!(seen.contains(" on the person's desktop\n"), "{seen}");
        let seen = client.works("observe", json!({}));
        assert!(seen.contains(" on the person's desktop\n"), "{seen}");
    });
}

#[test]
fn an_app_that_starts_on_the_agents_own_desktop_is_not_looked_for_on_the_persons() {
    let server = Server::new("both-slow-name");
    server.run(|client| {
        opens_slowly(client, 0);
        let finds = |client: &mut Client| {
            let text = client.fails("observe", json!({ "app": "notepad" }));
            assert!(text.contains(STARTS), "{text}");
            let theirs = "the person's desktop has one: `desktop` `person` reads that";
            assert!(text.contains(theirs), "{text}");
        };
        finds(client);
        // The same once another app has its window there.
        client.open_mail();
        finds(client);
        // By the name its windows are listed under, and the browser of an
        // address, which has no other name.
        let listed = |client: &mut Client, app: &str| {
            let text = client.fails("observe", json!({ "app": app }));
            assert!(text.contains(STARTS), "{app}: {text}");
        };
        listed(client, "NPP");
        let text = client.fails("observe", json!({ "app": "edge" }));
        assert!(!text.contains(STARTS), "{text}");
        server.own.yes.store(true, SeqCst);
        let (text, failed) = client.act(2, "open \"https://example.com\"");
        assert!(!failed, "{text}");
        listed(client, "edge");
        // With a word it is the person's, of which there are two.
        let named = json!({ "app": "notepad", "desktop": "person" });
        let text = client.fails("observe", named);
        assert!(text.contains("more than one window"), "{text}");
    });
}

#[test]
fn a_call_that_names_no_window_is_for_the_call_sent_last() {
    let server = Server::new("both-last");
    server.run(|client| {
        client.open_mail();
        client.read_persons();
        let act = json!({ "snapshot": 2, "commands": "wait 700" });
        let slow = client.call_later("act", act);
        sleep(Duration::from_millis(100));
        client.read_persons();
        // It ends after the call that was sent after it.
        client.result(slow);
        let seen = client.works("observe", json!({}));
        assert!(seen.starts_with("snapshot 5 on the person's"), "{seen}");
    });
}

#[test]
fn a_call_that_found_nothing_leaves_the_window_before_it() {
    let server = Server::new("both-last-none");
    server.run(|client| {
        client.read_persons();
        client.fails("observe", json!({ "app": "nope" }));
        client.act(0, "open \"Nope\"");
        let seen = client.works("observe", json!({}));
        assert!(seen.starts_with("snapshot 3 on the person's"), "{seen}");
    });
}

#[test]
fn in_auto_and_drive_mode_open_goes_where_its_number_is_from() {
    for mode in [Mode::Auto, Mode::Drive] {
        let mut server = Server::new(&format!("both-open-there-{}", mode.as_str()));
        server.mode = mode;
        server.run(|client| {
            client.read_persons();
            client.act(1, "open \"Mail\"");
            assert_eq!(server.person.done(), ["App(\"Mail\")"], "{mode:?}");
            assert_eq!(server.own.done(), [""; 0], "{mode:?}");
            client.open_mail();
            assert_eq!(server.own.done(), ["App(\"Mail\")"], "{mode:?}");
        });
    }
}
