//! One session of the server with several windows: `observe` goes from one
//! to the other and back, and `act` works in the one that was read last.

use std::time::Duration;

use offhand_core::config::{Config, Limits};
use offhand_core::desktop::Desktop;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::modes::Mode;
use offhand_core::perception::{Filter, Role};
use offhand_core::platform::fake::{FakePlatform, Received};
use offhand_core::platform::{ElementAction, ElementHandle, RawElement, WindowHandle};
use serde_json::json;

use super::Holder;
use super::own_tests::holder;
use crate::agents::seat;
use crate::agents_tests::Scratch;
use crate::args::Pick;
use crate::mcp::both_desk::Server;
use crate::mcp::test_client::{BACKGROUND, act, calls, calls_on, observe_mail};
use crate::test_desktop::{bare, desktop, hostile_desktop, is_clean, mail_to_open, window};

const NOTES: &str = "window 101 \"notepad\" \"notes.txt - Notepad\"";
const MAIL: WindowHandle = WindowHandle(103);

fn app(name: &str) -> Pick {
    Pick::App(name.to_owned())
}

/// A window `title` with a button, #2.
fn row(title: &str) -> RawElement {
    let mut row = RawElement::new(ElementHandle(50), Role::Button, "Row 12");
    row.capabilities.press = true;
    let mut root = bare(title);
    root.children.push(row);
    root
}

/// The number of an `observe` that worked.
fn read(holder: &mut Holder, platform: &mut FakePlatform, pick: &Pick) -> u64 {
    let read = holder.observe(platform, pick, &Filter::default());
    read.expect("the window reads").0
}

fn fails(holder: &mut Holder, platform: &mut FakePlatform, pick: &Pick) -> Error {
    let read = holder.observe(platform, pick, &Filter::default());
    read.expect_err("no window is read")
}

/// The lines of `status` that name windows.
fn windows(holder: &Holder) -> Vec<String> {
    let status = holder.status();
    let lines = status.lines().filter(|line| line.contains("window "));
    lines.map(str::to_owned).collect()
}

/// What an `act` adds to its answer when all its `lines` ran.
fn acts(holder: &mut Holder, platform: &mut FakePlatform, on: u64, lines: &str) -> Option<String> {
    let ran = holder.act(platform, on, lines).unwrap();
    assert_eq!(ran.stopped, None, "{lines}");
    holder.after(platform, &ran, None)
}

#[test]
fn a_session_goes_to_another_window_and_back() {
    let mut platform = desktop();
    let out = calls(
        &mut platform,
        BACKGROUND,
        &[
            ("observe", json!({ "window": 101 })),
            observe_mail(),
            ("status", json!({})),
            // Meant for the first, where #7 is nothing: not run here.
            act(1, "click #7"),
            act(2, "click #7"),
            ("observe", json!({ "title": "notes" })),
            act(3, "click #7"),
            ("observe", json!({})),
            ("status", json!({})),
        ],
    );
    assert!(out[1].0.starts_with("snapshot 2\nwindow 103 \"mail\" "));
    let status = &out[2].0;
    let mail = "window 103 \"mail\" \"Inbox (2)\\n#1 button \\\"OK\\\" click\"";
    let said = format!("\n{mail}\nother {NOTES}\nsnapshot 2\nrunning");
    assert!(status.ends_with(&said), "{status}");
    let stale = format!(
        "stale_ref: snapshot 1 is not the current one (2), which is of the {mail}; observe the \
         window that is meant"
    );
    assert_eq!(out[3], (stale, true));
    assert!(!out[4].1, "{}", out[4].0);
    assert!(out[5].0.starts_with(&format!("snapshot 3\n{NOTES}")));
    assert!(out[6].1 && out[6].0.contains("#7"), "{}", out[6].0);
    // One that names none reads the current one.
    assert!(out[7].0.starts_with(&format!("snapshot 4\n{NOTES}")));
    let said = format!("\n{NOTES}\nother {mail}\nsnapshot 4\nrunning");
    assert!(out[8].0.ends_with(&said), "{}", out[8].0);
    assert_eq!(platform.received().len(), 1);
}

#[test]
fn a_window_too_many_is_refused_and_nothing_is_told_of_it() {
    let config = Config {
        limits: Limits {
            session_windows: 2,
            ..Limits::default()
        },
        ..Config::default()
    };
    let script = [
        ("observe", json!({ "window": 101 })),
        observe_mail(),
        ("observe", json!({ "window": 102 })),
        act(2, "click #7"),
        ("observe", json!({ "window": 101 })),
    ];
    let out = calls_on(Ok(&mut desktop()), BACKGROUND, &config, &script);
    assert_eq!(
        out[2],
        (
            "refused: the session has as many windows as limits.session_windows allows (2): 101, \
             103; no other is added until one of them closes"
                .to_owned(),
            true
        )
    );
    assert!(!out[3].1 && !out[4].1, "the two go on as before: {out:?}");
}

#[test]
fn a_piece_of_a_text_is_never_read_in_another_window_than_its_number_is_of() {
    let mut platform = desktop();
    let script = [
        observe_mail(),
        ("observe", json!({ "within": 4, "from": 0 })),
        ("observe", json!({ "window": 101, "within": 4, "from": 0 })),
        act(1, "click #7"),
        ("observe", json!({ "window": 101 })),
        ("observe", json!({ "within": 4, "from": 0 })),
    ];
    let out = calls(&mut platform, BACKGROUND, &script);
    assert!(!out[1].1, "{}", out[1].0);
    let said = "stale_ref: the number is of another window than the one named here";
    assert!(out[2].1 && out[2].0.starts_with(said), "{}", out[2].0);
    assert!(!out[3].1, "it went nowhere: {}", out[3].0);
    // There is no #4 in this one.
    assert!(out[5].1, "{}", out[5].0);
}

#[test]
fn a_window_that_cannot_be_read_leaves_the_session_where_it_was() {
    let mut platform = desktop();
    let mut holder = Holder::new(BACKGROUND, &Config::default()).unwrap();
    let first = read(&mut holder, &mut platform, &app("mail"));
    let before = windows(&holder);
    let all = Filter::default();
    let notes = window(101, "notepad", "notes.txt - Notepad");
    platform.fail_after(1, Error::new(ErrorCode::PermissionMissing, "no access"));
    holder.read(&mut platform, &notes, &all).unwrap_err();
    // Nor does one whose answer cannot be made.
    let within = Filter {
        subtree: Some(99),
        ..Filter::default()
    };
    holder.read(&mut platform, &notes, &within).unwrap_err();
    assert_eq!(windows(&holder), before);
    for number in first..=first + 2 {
        let error = holder.act(&mut platform, number, "click #7").unwrap_err();
        assert_eq!(error.code, ErrorCode::StaleRef, "{number}");
    }
    let next = read(&mut holder, &mut platform, &Pick::Keyboard);
    assert!(next > first + 2);
    acts(&mut holder, &mut platform, next, "click #7");
}

#[test]
fn a_closed_window_is_let_go_of_and_no_other_is_read_in_its_place() {
    let mut platform = desktop();
    let mut holder = Holder::new(BACKGROUND, &Config::default()).unwrap();
    read(&mut holder, &mut platform, &Pick::Handle(WindowHandle(101)));
    read(&mut holder, &mut platform, &Pick::Handle(WindowHandle(102)));
    let mail = read(&mut holder, &mut platform, &app("mail"));
    platform.close(WindowHandle(102));
    let status = holder.status_after_look(&mut platform);
    assert!(
        !status.contains("todo") && status.contains("notes"),
        "{status}"
    );
    acts(&mut holder, &mut platform, mail, "click #7");
    platform.close(MAIL);
    // The person's window in front is not read for it, and none is named.
    let gone = fails(&mut holder, &mut platform, &Pick::Keyboard);
    assert_eq!(gone.code, ErrorCode::StaleRef);
    assert!(
        gone.message
            .starts_with("no window has the handle 103; name the one")
    );
    assert_eq!(windows(&holder), ["window none", &format!("other {NOTES}")]);
    fails(&mut holder, &mut platform, &Pick::Keyboard);
    read(&mut holder, &mut platform, &app("notepad"));
    assert_eq!(windows(&holder), [NOTES]);
}

/// A desktop of the agent's own with nothing on it but what `open` brings,
/// or the person's with their two Notepad windows.
fn opens(own: bool) -> FakePlatform {
    let mut platform = if own {
        FakePlatform::new()
    } else {
        mail_to_open()
    };
    platform.set_installed(&["Paint", "Some App"]);
    for (name, handle) in [("Paint", 105), ("Some App", 106)] {
        let shown = window(handle, name, "Apples");
        platform.brings(name, Duration::ZERO, shown, row("Apples"));
    }
    platform
}

#[test]
fn on_its_own_desktop_an_agent_opens_a_second_app_and_goes_back() {
    let mut platform = opens(true);
    let mut holder = holder(&Config::default());
    let first = acts(&mut holder, &mut platform, 0, "open \"Paint\"").unwrap();
    assert!(first.starts_with("snapshot 1\nwindow 105 "), "{first}");
    acts(&mut holder, &mut platform, 1, "click #2");
    let second = acts(&mut holder, &mut platform, 1, "open \"Some App\"").unwrap();
    // The answer is of the window it had, and says how to go on.
    let said = "this is window 105 \"Paint\" \"Apples\", not one that the last `open` brought: \
                observe that one, or name what is in it in the same act as its `open` line";
    assert!(second.contains(said), "{second}");
    let there = read(&mut holder, &mut platform, &app("Some App"));
    acts(&mut holder, &mut platform, there, "click #2");
    let (paint, some) = (
        "window 105 \"Paint\" \"Apples\"",
        "window 106 \"Some App\" \"Apples\"",
    );
    assert_eq!(windows(&holder), [some, &format!("other {paint}")]);
    let back = read(&mut holder, &mut platform, &app("Paint"));
    assert!(back > there);
    acts(&mut holder, &mut platform, back, "click #2");
    assert_eq!(windows(&holder), [paint, &format!("other {some}")]);

    // In one act, by what is in the window it brings.
    for closes in [false, true] {
        let mut platform = opens(true);
        let mut holder = super::own_tests::holder(&Config::default());
        acts(&mut holder, &mut platform, 0, "open \"Paint\"");
        let lines = "open \"Some App\"\nwait \"Apples\"";
        let there = acts(&mut holder, &mut platform, 1, lines).unwrap();
        assert!(there.contains("\nwindow 106 "), "{there}");
        assert_eq!(windows(&holder), [some, &format!("other {paint}")]);
        if closes {
            platform.close(WindowHandle(106));
            fails(&mut holder, &mut platform, &app("Nowhere"));
            assert_eq!(windows(&holder), ["window none", &format!("other {paint}")]);
        } else {
            read(&mut holder, &mut platform, &app("Paint"));
            assert_eq!(windows(&holder), [paint, &format!("other {some}")]);
        }
    }
}

#[test]
fn with_its_window_closed_a_session_opens_an_app_and_is_shown_that() {
    let mut platform = opens(true);
    let mut holder = holder(&Config::default());
    acts(&mut holder, &mut platform, 0, "open \"Paint\"");
    acts(&mut holder, &mut platform, 1, "click #2");
    platform.close(WindowHandle(105));
    fails(&mut holder, &mut platform, &Pick::Keyboard);
    let shown = acts(&mut holder, &mut platform, 1, "open \"Some App\"").unwrap();
    assert!(shown.starts_with("snapshot 2\nwindow 106 "), "{shown}");
}

#[test]
fn on_the_persons_desktop_an_agent_opens_a_second_app_and_goes_back() {
    for mode in [Mode::Auto, Mode::Drive] {
        let mut platform = opens(false);
        let mut holder = Holder::new(mode, &Config::default()).unwrap();
        let first = read(&mut holder, &mut platform, &Pick::Handle(WindowHandle(101)));
        acts(&mut holder, &mut platform, first, "open \"Paint\"");
        assert_eq!(windows(&holder), [NOTES], "{mode:?}");
        let there = read(&mut holder, &mut platform, &app("Paint"));
        acts(&mut holder, &mut platform, there, "wait 1");
        let back = read(&mut holder, &mut platform, &Pick::Handle(WindowHandle(101)));
        assert!(back > there, "{mode:?}");
        let other = "other window 105 \"Paint\" \"Apples\"";
        assert_eq!(windows(&holder), [NOTES, other], "{mode:?}");
        // What may be opened is what it was.
        let ran = holder.act(&mut platform, back, "open \"Solitaire\"");
        assert!(ran.unwrap().stopped.is_some(), "{mode:?}");
    }
}

#[test]
fn a_title_cannot_forge_a_line_of_a_status_with_several_windows() {
    let mut platform = hostile_desktop();
    platform.set_window(window(105, "other", "x"), bare("x"));
    let script = [
        ("observe", json!({})),
        ("observe", json!({ "window": 105 })),
        ("status", json!({})),
        act(1, "wait 1"),
        ("observe", json!({ "window": 104 })),
        act(2, "wait 1"),
    ];
    let out = calls(&mut platform, BACKGROUND, &script);
    for (at, lines) in [(2, 5), (3, 1), (5, 1)] {
        let text = &out[at].0;
        assert!(is_clean(&format!("{text}\n"), lines), "{text:?}");
    }
}

#[test]
fn the_list_shows_every_window_and_keeps_each_from_other_agents() {
    let scratch = Scratch::new("several");
    let config = scratch.config();
    let agent = || {
        let holder = Holder::new(BACKGROUND, &config).unwrap();
        holder.placed(seat(&config, "mcp", BACKGROUND, Desktop::Person))
    };
    let (mut first, mut second) = (agent(), agent());
    let (mut one, mut two) = (desktop(), desktop());
    for platform in [&mut one, &mut two] {
        let title = "notes.txt - Notepad";
        platform.set_window(window(101, "notepad", title), row(title));
    }
    let notes = Pick::Handle(WindowHandle(101));
    let seen = read(&mut first, &mut one, &app("mail"));
    acts(&mut first, &mut one, seen, "click #7");
    let seen = read(&mut first, &mut one, &notes);
    acts(&mut first, &mut one, seen, "click #2");
    first.tell();
    let (text, data) = scratch.show();
    let shown = text.lines().next().unwrap();
    let notes_here = NOTES.replace("window 101", "window");
    assert!(shown.contains(&format!(" {notes_here} claimed window \"mail\" ")));
    assert!(shown.ends_with(" claimed"), "{shown}");
    let agent = &data["agents"][0];
    assert_eq!(agent["window"]["app"], "notepad");
    assert_eq!(agent["other_windows"].as_array().unwrap().len(), 1);
    assert_eq!(agent["other_windows"][0]["app"], "mail");
    assert_eq!(data["agents"][1].get("other_windows"), None);
    // The second may read both, and works neither.
    for (pick, lines) in [(&app("mail"), "click #7"), (&notes, "click #2")] {
        let seen = read(&mut second, &mut two, pick);
        let refused = second.act(&mut two, seen, lines).unwrap_err();
        assert_eq!(refused.code, ErrorCode::Refused);
        assert!(refused.message.contains("agent 1 (mcp)"), "{refused}");
    }
    assert!(two.received().is_empty());
    // One it was kept off is no window of its own once it turned away.
    assert_eq!(windows(&second), [NOTES]);
    // One the first agent has no more is free.
    one.close(MAIL);
    first.status_after_look(&mut one);
    first.tell();
    let seen = read(&mut second, &mut two, &app("mail"));
    acts(&mut second, &mut two, seen, "click #7");
    let press = Received::Action(
        offhand_core::platform::ElementHandle(7),
        ElementAction::Press,
    );
    assert_eq!(two.received(), [press]);
}

#[test]
fn on_both_desktops_each_side_has_its_windows() {
    let server = Server::new("both-several");
    server.run(|client| {
        client.open_mail();
        client.read_persons();
        let seen = client.works("observe", json!({ "window": 101 }));
        assert!(seen.starts_with("snapshot 3 on the person's"), "{seen}");
        // The one on the agent's own is still the one read last there.
        assert!(!client.act(2, "set #4 \"a\"").1);
        let (text, failed) = client.act(1, "set #4 \"b\"");
        assert!(failed && text.contains("window 101 \"notepad\""), "{text}");
        let status = client.works("status", json!({}));
        assert_eq!(status.matches("\nother window ").count(), 1, "{status}");
        let listed = server.listed();
        assert_eq!(listed.len(), 1, "{listed:?}");
        assert_eq!(listed[0]["window"]["app"], "notepad");
        let others = listed[0]["other_windows"].as_array().unwrap();
        let apps = others.iter().map(|window| &window["title"]);
        assert_eq!(
            apps.collect::<Vec<_>>(),
            [crate::test_desktop::MAIL_TITLE, "Mine"]
        );
    });
    assert!(server.person.done().is_empty());
}
