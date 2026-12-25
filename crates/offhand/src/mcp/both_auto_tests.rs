//! A server on both desktops in auto mode: the person's desktop is worked in
//! it, with the setting, the question and the pause that go with it, and the
//! agent's own in background mode, which none of them touches.

use std::sync::atomic::Ordering::SeqCst;

use offhand_core::config::Allow;
use offhand_core::modes::Mode;
use serde_json::json;

use super::both_desk::{Client, Server};

/// The question of `drive.allow = "ask"`, as the desk lists it.
const ASKED: &str = "asked An AI agent asks to use your own mouse and keyboard";

/// A server in auto mode whose waits a test does not feel.
fn auto(name: &str, allow: Allow) -> Server {
    let mut server = Server::new(name);
    server.mode = Mode::Auto;
    server.config.drive.allow = allow;
    server.config.drive.pause_grace_millis = 0;
    server.config.drive.pause_quiet_millis = 20;
    server
}

/// What `status` says of the person's desktop and of the agent's own.
fn sides(client: &mut Client) -> [String; 2] {
    let status = client.works("status", json!({}));
    let (person, own) = status.split_once("\n\n").unwrap();
    assert!(
        person.starts_with("mode auto on the person's desktop\n"),
        "{status}"
    );
    assert!(
        own.starts_with("mode background on the agent's own desktop"),
        "{status}"
    );
    assert!(!own.contains("real input"), "{status}");
    [person.to_owned(), own.to_owned()]
}

fn events(done: &[String]) -> usize {
    done.iter().filter(|done| done.starts_with("Text(")).count()
}

#[test]
fn real_input_is_the_persons_side_alone() {
    let server = auto("both-auto", Allow::Always);
    server.run(|client| {
        client.open_mail();
        client.read_persons();
        let [person, _] = sides(client);
        let allowed = "\nreal input allowed (drive.allow = \"always\")\n";
        assert!(person.contains(allowed), "{person}");
        let (text, failed) = client.act(1, "set #4 \"a\"\ntype \"b\"");
        let ways = "ran 2 lines\nbehind: line 1; with real input: line 2\n";
        assert!(!failed && text.starts_with(ways), "{text}");
        // Background mode, whatever the server's mode is.
        for line in ["move #2", "key ctrl+c"] {
            let (text, failed) = client.act(2, line);
            assert!(failed && text.contains(": needs_drive: "), "{line}: {text}");
            assert!(!text.contains("Real input would do it"), "{text}");
        }
        let (text, failed) = client.act(2, "click #2");
        assert!(!failed && text.starts_with("ran 1 line\n"), "{text}");
        assert!(!text.contains("behind: "), "{text}");
    });
    assert_eq!(events(&server.person.done()), 1);
    assert_eq!(server.own.done(), ["App(\"Mail\")", "Press 21"]);
}

#[test]
fn the_person_is_asked_once_and_for_their_own_desktop_only() {
    for yes in [true, false] {
        let server = auto(&format!("both-auto-ask-{yes}"), Allow::Ask);
        server.person.yes.store(yes, SeqCst);
        server.run(|client| {
            client.open_mail();
            client.read_persons();
            client.act(2, "click #2");
            client.act(2, "move #2");
            client.act(1, "set #4 \"sam@example.com\"");
            let asked = [server.person.done(), server.own.done()].concat();
            assert!(!asked.iter().any(|done| done.starts_with("asked ")));
            for _ in 0..2 {
                let (text, failed) = client.act(1, "type \"b\"");
                assert_eq!(failed, !yes, "{text}");
                assert_eq!(text.contains(": needs_drive: "), !yes, "{text}");
            }
            let [person, _] = sides(client);
            let now = if yes {
                "\nreal input allowed by the person until"
            } else {
                "\nreal input refused until"
            };
            assert!(person.contains(now), "{person}");
        });
        let asked = |done: Vec<String>| done.iter().filter(|one| one.starts_with(ASKED)).count();
        assert_eq!(asked(server.person.done()), 1, "{yes}");
        assert_eq!(asked(server.own.done()), 0, "{yes}");
        assert_eq!(events(&server.person.done()), if yes { 2 } else { 0 });
    }
}

#[test]
fn with_never_the_persons_side_is_worked_from_behind_and_opens_nothing() {
    let server = auto("both-auto-never", Allow::Never);
    server.run(|client| {
        client.open_mail();
        client.read_persons();
        for line in ["type \"b\"", "open \"Mail\"", "window front"] {
            let (text, failed) = client.act(1, line);
            assert!(failed && text.contains(": needs_drive: "), "{line}: {text}");
            assert!(text.contains("drive.allow = \"never\""), "{line}: {text}");
        }
        let (text, failed) = client.act(1, "set #4 \"a\"");
        assert!(!failed, "{text}");
        let [person, _] = sides(client);
        assert!(person.contains("\nreal input refused (drive.allow = \"never\")\n"));
    });
    assert_eq!(server.person.done(), ["SetValue(\"a\") 4"]);
    assert_eq!(server.own.done(), ["App(\"Mail\")"]);
}

#[test]
fn the_persons_own_mouse_pauses_their_side_and_the_agents_own_goes_on() {
    let server = auto("both-auto-pause", Allow::Always);
    server.run(|client| {
        client.open_mail();
        client.read_persons();
        server.person.moves.store(true, SeqCst);
        let (text, failed) = client.act(1, "type \"b\"");
        assert!(failed && text.contains("the tool unpause lifts"), "{text}");
        let [person, own] = sides(client);
        assert!(person.contains("\npaused by the person's own mouse"));
        assert!(own.ends_with("\nrunning"), "{own}");
        // Their window is in front, so not even a line behind touches it.
        assert!(client.act(1, "set #4 \"a\"").1);
        let (text, failed) = client.act(2, "click #2");
        assert!(!failed, "{text}");
        assert_eq!(server.person.done(), [""; 0]);
        client.works("unpause", json!({}));
        let (text, failed) = client.act(1, "type \"b\"");
        assert!(!failed, "{text}");
    });
    assert_eq!(events(&server.person.done()), 1);
}
