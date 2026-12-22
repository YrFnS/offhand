//! `observe` on the agent's own desktop by the name `open` took, where the
//! app that name started is listed under another: its program's.

use offhand_core::config::Config;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::Filter;
use offhand_core::platform::fake::FakePlatform;

use super::Holder;
use super::own_tests::{holder, machine};
use crate::args::Pick;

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
