//! A session with a name: given, listed, and gone on with by a later server.

use offhand_core::config::Config;
use offhand_core::error::ErrorCode;
use offhand_core::modes::Mode;
use offhand_core::perception::Filter;
use offhand_core::platform::fake::FakePlatform;
use offhand_core::platform::{MadeBy, WindowHandle};
use serde_json::Value;

use super::Holder;
use crate::agents::{halt, seat};
use crate::agents_tests::Scratch;
use crate::args::Pick;
use crate::test_desktop::desktop;

/// A new server's session in drive mode, one more agent of `scratch`.
fn server(scratch: &Scratch) -> Holder {
    server_with(&scratch.config())
}

fn server_with(config: &Config) -> Holder {
    let holder = Holder::new(Mode::Drive, config).unwrap();
    let seat = seat(config, "mcp", Mode::Drive, holder.desktop());
    holder.placed(seat)
}

/// The scripted desktop, each window by the process 9.
fn machine() -> FakePlatform {
    let mut platform = desktop();
    for handle in [101, 102, 103] {
        let by = MadeBy::Process { id: 9, started: 1 };
        platform.set_made_by(WindowHandle(handle), by);
    }
    platform
}

/// `observe` with the session `name`: its text and its JSON.
fn named(
    holder: &mut Holder,
    platform: &mut FakePlatform,
    (name, pick): (&str, Pick),
) -> Result<(String, Value), (ErrorCode, String)> {
    let read = holder.observe_as(platform, (Some(name), &pick), &Filter::default());
    holder.tell();
    read.map(|(_, text, data)| (text, data))
        .map_err(|error| (error.code, error.message))
}

fn window(handle: u64) -> Pick {
    Pick::Handle(WindowHandle(handle))
}

#[test]
fn a_later_server_goes_on_in_the_windows_with_the_lines_counted() {
    let (scratch, mut platform) = (Scratch::new("goes-on"), machine());
    let mut first = server(&scratch);
    let (text, data) = named(&mut first, &mut platform, ("Orders", window(102))).unwrap();
    assert!(
        text.starts_with("session orders, a new one\nwindow 102 "),
        "{text}"
    );
    assert_eq!(data["session"]["goes_on"], false);
    // The name stays with the session, and need not be said again.
    let mail = (None, &window(103));
    let (number, ..) = first
        .observe_as(&mut platform, mail, &Filter::default())
        .unwrap();
    first.act(&mut platform, number, "wait 1\nwait 1").unwrap();
    let status = first.status_after_look(&mut platform);
    assert!(status.contains("\nsession orders\n"), "{status}");

    let mut second = server(&scratch);
    let error = named(&mut second, &mut platform, ("orders", Pick::Keyboard)).unwrap_err();
    assert_eq!(error.0, ErrorCode::Refused);
    let listed = second.status_after_look(&mut platform);
    let line = "sessions by name, for `session` of the first observe: orders (mail, in use by \
                another offhand)\n";
    assert!(listed.contains(line), "{listed}");
    // Nor is its app named to a server whose settings keep that out.
    let mut config = scratch.config();
    config.apps.hidden = vec!["Mail".to_owned()];
    let third = server_with(&config).status_after_look(&mut platform);
    let line = "orders (kept out by [apps], in use by another offhand)\n";
    assert!(third.contains(line) && !third.contains("mail"), "{third}");
    drop(first);
    let listed = second.status_after_look(&mut platform);
    assert!(listed.contains("observe: orders (mail)\n"), "{listed}");

    // The window it was in last, though another has the keyboard by now.
    let (text, data) = named(&mut second, &mut platform, ("orders", Pick::Keyboard)).unwrap();
    let goes_on = "session orders goes on where an earlier server left it, with 2 lines";
    assert!(text.starts_with(goes_on), "{text}");
    assert!(text.contains("\nwindow 103 "), "{text}");
    assert_eq!(data["session"]["goes_on"], true);
    let status = second.status_after_look(&mut platform);
    assert!(status.contains("\nother window 102 "), "{status}");
    assert!(!status.contains("sessions by name"), "{status}");
    assert_eq!(second.side.lines(), 2);
}

#[test]
fn nothing_is_gone_on_with_once_the_windows_are_closed() {
    let (scratch, mut platform) = (Scratch::new("closed"), machine());
    named(&mut server(&scratch), &mut platform, ("a", window(102))).unwrap();
    // Another program has the handle now.
    let other = MadeBy::Process { id: 10, started: 1 };
    platform.set_made_by(WindowHandle(102), other);
    let mut next = server(&scratch);
    let (text, _) = named(&mut next, &mut platform, ("a", Pick::Keyboard)).unwrap();
    assert!(
        text.starts_with("session a, a new one\nwindow 103 "),
        "{text}"
    );
}

#[test]
fn a_stop_by_the_person_ends_the_name() {
    let (scratch, mut platform) = (Scratch::new("name-stop"), machine());
    let mut holder = server(&scratch);
    named(&mut holder, &mut platform, ("a", window(102))).unwrap();
    halt(&scratch.halt(None)).unwrap();
    holder.tell();
    let mut next = server(&scratch);
    let (text, _) = named(&mut next, &mut platform, ("a", window(102))).unwrap();
    assert!(text.starts_with("session a, a new one\n"), "{text}");
}

#[test]
fn a_name_is_for_one_session_that_acts() {
    let (scratch, mut platform) = (Scratch::new("one-name"), machine());
    named(&mut server(&scratch), &mut platform, ("left", window(102))).unwrap();
    let mut holder = server(&scratch);
    let all = Filter::default();
    holder
        .observe_as(&mut platform, (None, &window(103)), &all)
        .unwrap();
    // It has a window, so it cannot go on with another session.
    let (code, why) = named(&mut holder, &mut platform, ("left", Pick::Keyboard)).unwrap_err();
    assert_eq!(code, ErrorCode::Refused);
    assert!(why.contains("in the first `observe` of a server"), "{why}");
    // A new name it may have, and one only.
    named(&mut holder, &mut platform, ("mine", Pick::Keyboard)).unwrap();
    named(&mut holder, &mut platform, ("MINE", Pick::Keyboard)).unwrap();
    let (code, why) = named(&mut holder, &mut platform, ("other", Pick::Keyboard)).unwrap_err();
    assert_eq!(code, ErrorCode::Refused);
    assert!(why.contains("goes by the name `mine`"), "{why}");
    let (code, _) = named(&mut holder, &mut platform, ("a/b", Pick::Keyboard)).unwrap_err();
    assert_eq!(code, ErrorCode::Refused, "it has a name already");

    let mut dry = Holder::new(Mode::DryRun, &scratch.config()).unwrap();
    let (code, why) = named(&mut dry, &mut platform, ("a", window(102))).unwrap_err();
    assert_eq!(code, ErrorCode::Refused);
    assert!(why.contains("in no list"), "{why}");
    // A window that cannot be read leaves no name behind.
    let mut fails = server(&scratch);
    named(&mut fails, &mut platform, ("fails", window(999))).unwrap_err();
    let status = fails.status_after_look(&mut platform);
    assert!(!status.contains("fails"), "{status}");
}
