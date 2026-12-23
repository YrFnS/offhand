//! `observe` on the agent's own desktop by the name `open` took, where the
//! app that name started is listed under another: its program's. And lines
//! that name what is in the window of an app they open.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use offhand_core::config::Config;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::modes::Mode;
use offhand_core::perception::Filter;
use offhand_core::platform::fake::{FakePlatform, Received};
use offhand_core::platform::{ElementAction, ElementHandle, Platform, WindowHandle};

use super::Holder;
use super::own_tests::{holder, machine};
use crate::args::Pick;
use crate::mcp::test_client::one_window;
use crate::test_desktop::{bare, mail_to_open, window};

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

/// What `observe` with `pick` answers on the empty desktop of an agent
/// whose person has the app `Some App` open, and how often that was asked.
fn missed(pick: &Pick, holder: Holder) -> (String, usize) {
    let asked = Rc::new(Cell::new(0));
    let count = asked.clone();
    let mut holder = holder.that_knows(move |app| {
        count.set(count.get() + 1);
        app == "Some App"
    });
    let read = holder.observe(&mut FakePlatform::new(), pick, &Filter::default());
    (read.unwrap_err().message, asked.get())
}

#[test]
fn an_app_only_the_person_has_open_is_said_to_be_out_of_reach() {
    let own = || holder(&Config::default());
    let app = |name: &str| Pick::App(name.to_owned());
    let (said, asked) = missed(&app("Some App"), own());
    let hint = "no window belongs to the app `Some App`; the person has one open on their own \
                desktop, which this server does not reach. To work in that one, ask them to \
                start it with `--desktop both`; the agent's own desktop starts empty";
    assert!(said.starts_with(hint), "{said}");
    assert_eq!(asked, 1);
    let (said, _) = missed(&app("charmap"), own());
    assert!(!said.contains("the person has"), "{said}");
    // Nobody asks about words of a title, nor on the person's desktop.
    let title = Pick::Title("Some App".to_owned());
    assert_eq!(missed(&title, own()).1, 0);
    let persons = Holder::new(Mode::Background, &Config::default()).unwrap();
    assert_eq!(missed(&app("Some App"), persons).1, 0);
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
    let (mut platform, mut holder) = (mail_to_open(), holder(&one_window()));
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
    let (mut platform, mut holder) = (mail_to_open(), holder(&Config::default()));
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
    let said = "no window that `open \"Slow App\"` brought can be told from the others, so \
                nothing after that line was done; the windows there: 101 ";
    assert!(
        stop.error.message.starts_with(said),
        "{}",
        stop.error.message
    );
    assert!(platform.received().is_empty());
    assert!(holder.status().contains("\nwindow none\n"));
}

#[test]
fn an_act_after_an_open_alone_does_not_look_in_the_window_from_before_it() {
    // With the window added to the answer, and with that turned off; with
    // the elements of a text alone; and when the old window changed, too.
    let chars = Config::default().limits.act_window_chars;
    for (chars, text, changes) in [
        (0, None, false),
        (chars, None, false),
        (chars, Some("ana"), false),
        (chars, Some("nowhere"), false),
        (chars, None, true),
        (chars, Some("ana"), true),
    ] {
        let mut config = Config::default();
        config.limits.settle_quiet_millis = 1;
        config.limits.settle_most_millis = 50;
        config.limits.act_window_chars = chars;
        let (mut platform, mut holder) = (mail_to_open(), holder(&config));
        platform.set_installed(&["Mail", "Paint"]);
        let brought = window(105, "paint", "Paint");
        platform.brings("Paint", Duration::ZERO, brought, bare("Paint"));
        let lines = "open \"Mail\"\nclick \"hello from ana\"";
        let ran = holder.act(&mut platform, 0, lines).unwrap();
        assert_eq!((ran.done, ran.stopped.clone()), (2, None));
        let mail = Pick::App("mail".to_owned());
        let read = holder.observe(&mut platform, &mail, &Filter::default());
        let (number, ..) = read.unwrap();

        let ran = holder.act(&mut platform, number, "open \"Paint\"").unwrap();
        assert_eq!((ran.done, ran.stopped.clone()), (1, None));
        if changes {
            let mut now = platform.snapshot(WindowHandle(103)).unwrap();
            now.children[0].name = "1 message".to_owned();
            platform.set_window(window(103, "mail", "Mail"), now);
        }
        let after = holder.after(&mut platform, &ran, text);
        // Every answer says that this is the old window.
        // An `open` before that one may well have brought it.
        let said = [
            "this is window 103 \"mail\"",
            "not one that the last `open` brought",
        ];
        let told = (after.as_ref()).is_some_and(|after| said.iter().all(|it| after.contains(it)));
        assert_eq!(told, chars > 0, "{text:?} {changes}: {after:?}");
        let number = number + u64::from(changes);

        // And the name may mean either, until `observe` was asked for one.
        let press = "click \"hello from ana\"";
        let refused = holder.act(&mut platform, number, press).unwrap_err();
        assert_eq!(refused.code, ErrorCode::StaleRef);
        assert!(refused.message.starts_with("an `open` line ran since"));
        assert_eq!(platform.received().len(), 1);
        let read = holder.observe(&mut platform, &mail, &Filter::default());
        let ran = holder.act(&mut platform, read.unwrap().0, press).unwrap();
        assert_eq!((ran.done, ran.stopped), (1, None));
        assert_eq!(platform.received().len(), 2);
    }
}
