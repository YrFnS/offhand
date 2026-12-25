//! A server on both desktops: which of the two a call goes to, and that on
//! each it may do what a server on that desktop alone may.

use offhand_core::config::Config;
use offhand_core::desktop::{Desktop, Desktops};
use offhand_core::modes::Mode;
use serde_json::json;

use super::both_desk::{Client, Server};
use super::test_client::{hello, request, text};
use super::{named, on_both, serve_session};
use crate::agents::halt;
use crate::args::McpArgs;
use crate::test_desktop::{MAIL_TITLE, desktop, golden};

/// The owner's case: an app the person has open, behind another window.
#[test]
fn an_app_the_person_has_open_is_read_and_filled_in_with_two_calls() {
    let server = Server::new("both-case");
    server.run(|client| {
        let seen = client.works("observe", json!({ "app": "mail" }));
        let first = "snapshot 1 on the person's desktop\nwindow 103 \"mail\" ";
        assert!(seen.starts_with(first), "{seen}");
        let (text, failed) = client.act(1, "set #4 \"ana@example.com\"");
        assert!(!failed && text.starts_with("ran 1 line"), "{text}");
    });
    assert_eq!(server.person.done(), ["SetValue(\"ana@example.com\") 4"]);
    assert_eq!(server.own.done(), [""; 0]);
}

#[test]
fn a_call_goes_to_the_desktop_its_snapshot_came_from() {
    let server = Server::new("both-number");
    server.run(|client| {
        client.open_mail();
        client.read_persons();
        assert!(!client.act(2, "set #4 \"a\"").1);
        // The text it holds: the window reads as before, and gets no new number.
        assert!(!client.act(1, "set #4 \"sam@example.com\"").1);
        // The window of the latest call is the one a call with no choice
        // is for.
        let seen = client.works("observe", json!({}));
        assert!(seen.starts_with("snapshot 3 on the person's"), "{seen}");
        assert!(!client.act(2, "set #4 \"c\"").1);
        let seen = client.works("observe", json!({}));
        assert!(seen.starts_with("snapshot 4 on the agent's own"), "{seen}");
        // Old numbers, and ones that no snapshot has yet.
        for number in [0, 1, 2, 5, 6, 8, 9, u64::MAX] {
            let (text, failed) = client.act(number, "set #4 \"no\"\nopen \"Mail\"");
            assert!(failed && text.contains("stale_ref"), "{number}: {text}");
        }
        let text = client.fails("act", json!({ "commands": "set #4 \"no\"" }));
        assert!(text.starts_with("invalid_args: `snapshot` is"), "{text}");
    });
    let set = |text: &str, element| format!("SetValue(\"{text}\") {element}");
    assert_eq!(server.person.done(), [set("sam@example.com", 4)]);
    let own = ["App(\"Mail\")".to_owned(), set("a", 23), set("c", 23)];
    assert_eq!(server.own.done(), own);
}

#[test]
fn open_starts_nothing_on_the_persons_desktop_by_accident() {
    for mode in [Mode::Background, Mode::Auto, Mode::Drive] {
        let mut server = Server::new(&format!("both-open-{}", mode.as_str()));
        server.mode = mode;
        server.run(|client| {
            // Before any window was read, and with a number of the person's
            // that names no snapshot.
            for number in [1, 3] {
                let (text, failed) = client.act(number, "open \"Mail\"");
                assert!(failed && text.starts_with("stale_ref: "), "{text}");
            }
            client.read_persons();
            client.open_mail();
            if mode == Mode::Background {
                let (text, _) = client.act(1, "open \"Mail\"");
                assert!(text.contains(": needs_drive: "), "{text}");
            }
        });
        assert_eq!(server.person.done(), [""; 0], "{mode:?}");
        assert_eq!(server.own.done(), ["App(\"Mail\")"], "{mode:?}");
    }
}

#[test]
fn background_mode_posts_nothing_on_the_persons_desktop() {
    let server = Server::new("both-background");
    server.run(|client| {
        client.open_mail();
        client.read_persons();
        for line in [
            "move #2",
            "click #6 right",
            "click #6 double",
            "click #8",
            "drag #6 #7",
            "type \"a\"",
            "key ctrl+a",
            "window front",
        ] {
            let (text, failed) = client.act(1, line);
            assert!(failed && text.contains(": needs_drive: "), "{line}: {text}");
        }
    });
    assert_eq!(server.person.done(), [""; 0]);
}

#[test]
fn a_line_with_a_risk_word_is_asked_about_on_either_desktop() {
    let server = Server::new("both-risk");
    server.run(|client| {
        client.open_mail();
        client.read_persons();
        for (number, line) in [(1, "click #2"), (2, "click \"Send\"")] {
            // Nobody answers.
            let (text, failed) = client.act(number, line);
            assert!(failed && text.contains(": needs_confirm: "), "{text}");
        }
    });
    let asked = |done: Vec<String>| {
        let [question] = &done[done.len() - 1..] else {
            unreachable!()
        };
        question.starts_with("asked ") && question.contains("Send")
    };
    assert_eq!(server.person.done().len(), 1);
    assert!(asked(server.person.done()) && asked(server.own.done()));
}

#[test]
fn a_window_on_both_is_the_agents_own_and_the_answer_says_so() {
    let server = Server::new("both-both");
    server.run(|client| {
        client.open_mail();
        let seen = client.works("observe", json!({ "app": "mail" }));
        let first = "snapshot 4 on the agent's own desktop; the person's desktop has one open \
                     too: `desktop` `person` reads that\nwindow 203 ";
        assert!(seen.starts_with(first), "{seen}");
        let seen = client.works("observe", json!({ "app": "mail", "json": true }));
        let data: serde_json::Value = serde_json::from_str(&seen).unwrap();
        assert_eq!(
            (&data["number"], &data["desktop"]),
            (&6.into(), &"own".into())
        );
        assert_eq!(data["also_on"], "person");
        assert!(
            client
                .read_persons()
                .starts_with("snapshot 1 on the person's desktop\n")
        );
        let own = client.works("observe", json!({ "title": "Mine" }));
        assert!(
            own.starts_with("snapshot 8 on the agent's own desktop\n"),
            "{own}"
        );
        for wrong in [json!("both"), json!("other"), json!(1)] {
            let text = client.fails("observe", json!({ "app": "mail", "desktop": wrong }));
            assert!(
                text.starts_with("invalid_args: `desktop` must be "),
                "{text}"
            );
        }
    });
}

#[test]
fn a_window_found_nowhere_is_said_to_be_on_neither_and_no_title_is_given() {
    let server = Server::new("both-none");
    server.run(|client| {
        for pick in [json!({ "app": "charmap" }), json!({ "title": "Accounts" })] {
            let text = client.fails("observe", pick);
            for part in [
                "invalid_args: no window ",
                "; the person's desktop has none either; ",
                "call act with snapshot 0 and the line `open \"App Name\"`",
            ] {
                assert!(text.contains(part), "{text}");
            }
            for titled in ["Notepad", "notes", "todo", "Inbox"] {
                assert!(!text.contains(titled), "{text}");
            }
        }
        // As a server on the person's desktop alone answers.
        let text = client.fails("observe", json!({ "app": "notepad" }));
        assert!(text.contains("more than one window belongs to"), "{text}");
        assert!(text.contains("101, 102"), "{text}");
    });
}

#[test]
fn both_have_one_count_of_lines_and_one_place_in_the_list() {
    let mut server = Server::new("both-one");
    server.config.limits.session_lines = 3;
    server.run(|client| {
        client.open_mail();
        client.read_persons();
        let listed = server.listed();
        assert_eq!(listed.len(), 1, "{listed:?}");
        for (key, said) in [("desktop", "both"), ("client", "test"), ("state", "ready")] {
            assert_eq!(listed[0][key], said, "{listed:?}");
        }
        assert_eq!(listed[0]["window"]["title"], MAIL_TITLE);
        assert_eq!(listed[0]["other_windows"][0]["title"], "Mine");
        let (line, _) = server.folder.show();
        assert!(line.ends_with(" window \"mail\" \"Mine\"\n"), "{line}");
        // One line was the `open`.
        assert!(!client.act(1, "set #4 \"sam@example.com\"").1);
        assert!(!client.act(2, "set #4 \"b\"").1);
        for number in [1, 2] {
            let (text, failed) = client.act(number, "set #4 \"c\"");
            assert!(failed && text.contains("limits.session_lines"), "{text}");
        }
        let status = client.works("status", json!({}));
        assert_eq!(status.matches("used up: ").count(), 2, "{status}");
    });
    assert!(server.listed().is_empty());
}

/// `observe` and `act` are refused on both, for the reason `why`.
fn both_refuse(client: &mut Client, why: &str) {
    for desktop in ["own", "person"] {
        let text = client.fails("observe", json!({ "desktop": desktop }));
        assert!(
            text.starts_with("refused: ") && text.contains(why),
            "{text}"
        );
    }
    for number in [1, 2] {
        let (text, failed) = client.act(number, "set #4 \"no\"");
        assert!(failed && text.contains(why), "{text}");
    }
}

#[test]
fn a_stop_from_outside_and_one_of_the_caller_stop_both() {
    let server = Server::new("both-stop");
    server.run(|client| {
        client.open_mail();
        client.read_persons();
        assert_eq!(client.works("stop", json!({})), "stopped");
        both_refuse(client, "the tool resume lifts the stop");
        let status = client.works("status", json!({}));
        assert_eq!(
            status.matches("stopped by the caller").count(),
            2,
            "{status}"
        );
        assert!(!status.contains("the session is stopped"), "{status}");
        assert_eq!(server.listed()[0]["state"], "paused");
        assert_eq!(client.works("resume", json!({})), "resumed");
        client.works("status", json!({}));
        assert_eq!(server.listed()[0]["state"], "ready");
        assert!(!client.act(1, "set #4 \"a\"").1 && !client.act(2, "set #4 \"b\"").1);
        // `offhand stop 1`, which nothing lifts.
        halt(&server.folder.halt(Some(1))).unwrap();
        both_refuse(client, "from outside");
        assert!(client.fails("resume", json!({})).contains("from outside"));
    });
}

#[test]
fn the_stop_key_stops_both_whichever_of_them_saw_it() {
    for first in [Desktop::Person, Desktop::Own] {
        let server = Server::new(&format!("both-key-{}", first.as_str()));
        server.run(|client| {
            // Only this one has a window, and so a watch on the key.
            let calls = match first {
                Desktop::Person => {
                    client.read_persons();
                    server.person.press_stop_key();
                    let (text, failed) = client.act(0, "open \"Mail\"");
                    assert!(failed, "{text}");
                    text
                }
                Desktop::Own => {
                    client.open_mail();
                    server.own.press_stop_key();
                    client.fails("observe", json!({ "desktop": "person" }))
                }
            };
            assert!(calls.contains("with the stop key"), "{calls}");
            both_refuse(client, "with the stop key");
            let status = client.works("status", json!({}));
            let stopped = status.matches("stopped by the person at the machine");
            assert_eq!(stopped.count(), 2, "{status}");
        });
        assert_eq!(server.person.done(), [""; 0]);
    }
}

#[test]
fn status_says_both_and_drive_mode_is_the_persons_desktop_alone() {
    let mut server = Server::new("both-status");
    server.mode = Mode::Drive;
    server.run(|client| {
        let status = client.works("status", json!({}));
        let (person, own) = status.split_once("\n\n").unwrap();
        let on = "mode drive on the person's desktop\nwindow none\nsnapshot none\nagent 1\nrunning";
        assert_eq!(person, on);
        let on = "mode background on the agent's own desktop, which starts empty: ";
        assert!(
            own.starts_with(on) && own.ends_with("\nagent 1\nrunning"),
            "{own}"
        );
        // Only the person's side can be paused, and is not.
        let text = client.fails("unpause", json!({}));
        assert!(text.contains("the session is not paused"), "{text}");
        assert!(
            client
                .fails("status", json!({ "x": 1 }))
                .contains("unknown argument")
        );
    });
}

#[test]
fn the_tools_list_answer_of_a_server_on_both_is_a_contract() {
    let server = Server::new("both-list");
    let list = server.run(|client| {
        let id = client.send("tools/list", json!({}));
        client.reply(id)
    });
    let list = format!("{:#}\n", list["result"]);
    assert_eq!(list, golden("mcp_tools_list_both.json"));
}

/// The two servers that act on nothing: each is one on the person's desktop
/// alone, and says that it is not what was asked for.
#[test]
fn a_server_that_acts_on_nothing_is_not_on_both() {
    let acts = |mode| McpArgs {
        mode: Some(mode),
        ..McpArgs::default()
    };
    let read_only = McpArgs {
        read_only: true,
        ..McpArgs::default()
    };
    let both = |args: &McpArgs, mode, chosen, set| {
        let mut config = Config {
            default_desktop: set,
            ..Config::default()
        };
        let desktop = named(chosen, &mut config);
        on_both(args, mode, desktop, &config)
    };
    let (chosen, person) = (Some(Desktops::Both), Desktops::Person);
    for mode in [Mode::Background, Mode::Auto, Mode::Drive] {
        assert!(both(&acts(mode), mode, chosen, person));
        assert!(both(&acts(mode), mode, None, Desktops::Both));
        // What the line names counts, and not the setting.
        for one in [Desktops::Person, Desktops::Own] {
            assert!(!both(&acts(mode), mode, Some(one), Desktops::Both));
        }
    }
    for args in [acts(Mode::DryRun), read_only] {
        assert!(!both(&args, Mode::DryRun, chosen, person));
        let config = Config {
            default_desktop: Desktops::Both,
            ..Config::default()
        };
        let set = json!({ "snapshot": 1, "commands": "set #4 \"no\"" });
        let calls = [
            hello(),
            request(1, "tools/call", json!({ "name": "status" })),
            request(2, "tools/call", json!({ "name": "observe" })),
            request(3, "tools/call", json!({ "name": "act", "arguments": set })),
        ];
        let input: String = calls.iter().map(|call| format!("{call}\n")).collect();
        let (mut input, mut output) = (input.as_bytes(), Vec::new());
        let io = (&mut input as _, &mut output as _);
        let made = |_: &Config, on| {
            assert_eq!(on, Desktop::Person);
            Ok((Box::new(desktop()) as _, None))
        };
        serve_session(&args, None, &config, io, made, |_, _| false).unwrap();
        let output = String::from_utf8(output).unwrap();
        let replies: Vec<serde_json::Value> = (output.lines())
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        let status = text(&replies[1]);
        assert!(
            status.starts_with("mode dry-run on the person's desktop"),
            "{status}"
        );
        assert!(
            status.contains("the agent's own desktop was asked for"),
            "{status}"
        );
        assert!(text(&replies[2]).starts_with("snapshot 1\n"));
        let acted = replies[3]["result"]["content"][0]["text"].as_str();
        assert_eq!(acted.map(|text| text.starts_with("would run 1 line")), {
            (!args.read_only).then_some(true)
        });
    }
}
