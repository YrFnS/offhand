//! When a server on the agent's own desktop shows it to the person: from
//! the first `open` on, before a line of that batch runs, and never for a
//! server that opened nothing.

use offhand_core::config::Config;
use offhand_core::desktop::Shown;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::Filter;
use offhand_core::platform::Platform;
use offhand_core::platform::fake::FakePlatform;

use super::Holder;
use super::own_tests::{BEGIN, OWN, holder, machine};
use crate::args::Pick;

/// A server as it starts: the watch window is still to come.
fn started() -> (FakePlatform, Holder) {
    let mut holder = holder(&Config::default());
    holder.shown(Some(Shown::AtFirstOpen));
    (machine(), holder)
}

fn status(holder: &mut Holder, platform: &mut FakePlatform) -> String {
    holder.status_after_look(platform)
}

fn said(shown: &Shown) -> String {
    let rest = "window none\nsnapshot none\nrunning";
    format!("{OWN}{BEGIN}\n{}\n{rest}", shown.said())
}

#[test]
fn a_server_that_opened_nothing_shows_the_person_nothing() {
    let (mut platform, mut holder) = started();
    for _ in 0..2 {
        assert_eq!(
            status(&mut holder, &mut platform),
            said(&Shown::AtFirstOpen)
        );
    }
    let missing = Pick::App("Mail App".to_owned());
    let missed = holder.observe(&mut platform, &missing, &Filter::default());
    assert!(missed.is_err());
    // Nor does an `act` that opens nothing: one that cannot be read, one
    // that only waits, and one for an element that nothing showed.
    assert!(holder.act(&mut platform, 0, "no such line").is_err());
    assert_eq!(holder.act(&mut platform, 0, "wait 1").unwrap().done, 1);
    let _ = holder.act(&mut platform, 7, "click #1");
    assert!(!platform.shown_to_person(), "nothing was opened there yet");
    let still = status(&mut holder, &mut platform);
    assert_eq!(still, said(&Shown::AtFirstOpen));
}

#[test]
fn the_first_open_shows_the_desktop_and_a_later_one_makes_no_second_window() {
    let (mut platform, mut holder) = started();
    let ran = holder.act(&mut platform, 0, "open \"Mail\"").unwrap();
    assert_eq!((ran.done, ran.stopped), (1, None));
    assert!(platform.shown_to_person());
    assert_eq!(status(&mut holder, &mut platform), said(&Shown::Yes));
    // One that is lost is the platform's to put back, as it was before.
    platform.set_shown(false);
    holder.act(&mut platform, 0, "open \"Mail\"").unwrap();
    assert!(!platform.shown_to_person(), "no open asks for it again");
    assert_eq!(status(&mut holder, &mut platform), said(&Shown::Lost));
}

#[test]
fn a_window_that_no_open_put_there_is_not_acted_on_unseen() {
    let (mut platform, mut holder) = started();
    let mail = Pick::App("mail".to_owned());
    let read = holder.observe(&mut platform, &mail, &Filter::default());
    let (snapshot, _, _) = read.unwrap();
    assert!(!platform.shown_to_person(), "it was only read");
    holder.act(&mut platform, snapshot, "click #7").unwrap();
    assert!(platform.shown_to_person());
}

#[test]
fn a_watch_window_that_cannot_be_made_stops_no_line_and_status_says_why() {
    let (mut platform, mut holder) = started();
    platform.fail_next(Error::new(ErrorCode::Io, "no watch window"));
    let ran = holder.act(&mut platform, 0, "open \"Mail\"").unwrap();
    assert_eq!((ran.done, ran.stopped), (1, None), "the app opens");
    let failed = Shown::Failed("no watch window".to_owned());
    assert_eq!(status(&mut holder, &mut platform), said(&failed));
}

#[test]
fn an_act_shows_nothing_when_the_watch_window_is_off_or_the_desktop_is_the_persons() {
    for shown in [Some(Shown::Off), None] {
        let (mut platform, mut holder) = started();
        holder.shown(shown);
        holder.act(&mut platform, 0, "open \"Mail\"").unwrap();
        assert!(!platform.shown_to_person());
    }
}
