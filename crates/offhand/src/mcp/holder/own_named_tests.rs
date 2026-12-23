//! `observe` on the agent's own desktop by the name `open` took, where the
//! app that name started is listed under another: its program's. And lines
//! that name what is in the window of an app they open.

use offhand_core::config::Config;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::Filter;
use offhand_core::platform::fake::{FakePlatform, Received};
use offhand_core::platform::{ElementAction, ElementHandle};

use super::Holder;
use super::own_tests::{holder, machine};
use crate::args::Pick;
use crate::test_desktop::{bare, window};

/// A server on a machine where the app called `name` is listed as `app`,
/// after an `act` has opened it.
fn opened(name: &str, app: &str) -> (FakePlatform, Holder) {
    let (mut platform, mut holder) = (machine(), holder(&Config::default()));
    platform.set_installed(&[name]);
    platform.set_program(name, app);
    let ran = holder.act(&mut platform, 0, &format!("open \"{name}\""));
    assert_eq!(ran.unwrap().stopped, None);
    (platform, holder)
}

fn observe(holder: &mut Holder, platform: &mut FakePlatform, app: &str) -> Result<String, Error> {
    let read = holder.observe(platform, &Pick::App(app.to_owned()), &Filter::default());
    read.map(|(_, text, _)| text)
}

#[test]
fn an_app_is_observed_by_the_name_it_was_opened_by_each_time() {
    let (mut platform, mut holder) = opened("Post Office", "mail");
    // The first call binds the window, and a later one names it again.
    for name in ["Post Office", "post office", "mail"] {
        let text = observe(&mut holder, &mut platform, name).unwrap();
        assert!(text.starts_with("window 103 \"mail\""), "{name}: {text}");
    }
}

#[test]
fn a_name_that_opened_nothing_finds_nothing() {
    let (mut platform, mut holder) = (machine(), holder(&Config::default()));
    platform.set_installed(&["Post Office"]);
    platform.set_program("Post Office", "mail");
    let missed = observe(&mut holder, &mut platform, "Post Office").unwrap_err();
    assert_eq!(missed.code, ErrorCode::InvalidArgs);
    let said = "no window belongs to the app `Post Office`; the windows on";
    assert!(missed.message.starts_with(said), "{}", missed.message);
}

#[test]
fn a_window_whose_app_has_that_very_name_comes_first() {
    let (mut platform, mut holder) = opened("Mail", "notepad");
    let text = observe(&mut holder, &mut platform, "Mail").unwrap();
    assert!(text.starts_with("window 103 \"mail\""), "{text}");
}

#[test]
fn an_opened_app_with_no_window_yet_or_several_binds_none() {
    let (mut platform, mut holder) = opened("Slow App", "slow");
    let missed = observe(&mut holder, &mut platform, "Slow App").unwrap_err();
    let said = "no window belongs to the app `Slow App`; the windows on";
    assert!(missed.message.starts_with(said), "{}", missed.message);

    let (mut platform, mut holder) = opened("Text Editor", "notepad");
    let several = observe(&mut holder, &mut platform, "Text Editor").unwrap_err();
    let said = "more than one window belongs to the app `notepad`: 101, 102; pass one";
    assert!(several.message.starts_with(said), "{}", several.message);
}

#[test]
fn one_act_opens_an_app_and_works_in_its_window_by_name() {
    let (mut platform, mut holder) = (machine(), holder(&Config::default()));
    let lines = "open \"Mail\"\nwait \"2 messages\"\nclick \"hello from ana\"";
    let ran = holder.act(&mut platform, 0, lines).unwrap();
    assert_eq!((ran.done, ran.stopped.clone()), (3, None));
    let press = Received::Action(ElementHandle(7), ElementAction::Press);
    assert_eq!(platform.received(), [press]);
    let after = holder.after(&mut platform, &ran, None).unwrap();
    assert!(
        after.starts_with("snapshot 1\nwindow 103 \"mail\""),
        "{after}"
    );
    assert!(holder.status().contains("\nsnapshot 1\n"));
    // A line ran on it, so it is the session's window for good.
    platform.set_window(window(105, "paint", "Paint"), bare("Paint"));
    let other = observe(&mut holder, &mut platform, "paint");
    assert_eq!(other.unwrap_err().code, ErrorCode::Refused);
}

#[test]
fn a_window_only_waited_in_may_still_be_changed_for_another() {
    let (mut platform, mut holder) = (machine(), holder(&Config::default()));
    let ran = holder.act(&mut platform, 0, "open \"Mail\"\nwait \"2 messages\"");
    assert_eq!(ran.unwrap().stopped, None);
    platform.set_window(window(105, "paint", "Paint"), bare("Paint"));
    let text = observe(&mut holder, &mut platform, "paint").unwrap();
    assert!(text.starts_with("window 105 \"paint\""), "{text}");
}

#[test]
fn an_app_that_shows_no_window_stops_the_line_that_names_what_is_in_it() {
    let mut config = Config::default();
    config.limits.settle_most_millis = 50;
    let (mut platform, mut holder) = (machine(), holder(&config));
    platform.set_installed(&["Slow App"]);
    let lines = "open \"Slow App\"\nclick \"hello from ana\"";
    let ran = holder.act(&mut platform, 0, lines).unwrap();
    let stop = ran.stopped.unwrap();
    assert_eq!((ran.done, stop.line), (1, 2));
    let said = "no window belongs to the app `Slow App`; the windows on";
    assert!(
        stop.error.message.starts_with(said),
        "{}",
        stop.error.message
    );
    assert!(platform.received().is_empty());
    assert!(holder.status().contains("\nwindow none\n"));
}
