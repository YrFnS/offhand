//! What `act` adds to its answer: the window as its lines left it.

use std::time::{Duration, Instant};

use offhand_core::config::{Config, Limits};
use offhand_core::error::{Error, ErrorCode};
use offhand_core::perception::Filter;
use offhand_core::platform::fake::FakePlatform;
use offhand_core::platform::{Platform, WindowHandle};
use offhand_core::session::BatchResult;

use super::Holder;
use super::own_tests::{BEGIN, OWN, holder, machine};
use crate::act_text::EARLY;
use crate::args::Pick;
use crate::test_desktop::{bare, window};

const MAIL: WindowHandle = WindowHandle(103);

/// Runs `lines` as the tool `act` does: the result, and what it adds.
fn act(
    holder: &mut Holder,
    platform: &mut FakePlatform,
    snapshot: u64,
    lines: &str,
) -> (BatchResult, Option<String>) {
    let result = holder.act(platform, snapshot, lines).unwrap();
    let added = holder.after(platform, &result, None);
    (result, added)
}

fn observe(holder: &mut Holder, platform: &mut FakePlatform, app: &str) -> Result<u64, ErrorCode> {
    let read = holder.observe(platform, &Pick::App(app.to_owned()), &Filter::default());
    read.map(|(number, ..)| number).map_err(|error| error.code)
}

fn limits(change: impl FnOnce(&mut Limits)) -> Config {
    let mut config = Config::default();
    config.limits.settle_quiet_millis = 1;
    config.limits.settle_most_millis = 50;
    change(&mut config.limits);
    config
}

/// A server on the agent's own desktop that has opened "Mail".
fn opened(config: &Config) -> (Holder, FakePlatform, Option<String>) {
    let (mut platform, mut holder) = (machine(), holder(config));
    let (result, added) = act(&mut holder, &mut platform, 0, "open \"Mail\"");
    assert_eq!((result.done, result.stopped), (1, None));
    (holder, platform, added)
}

/// Gives the mail window this title and another address in "To".
fn change(title: &str, platform: &mut FakePlatform) {
    let mut tree = platform.snapshot(MAIL).unwrap();
    tree.name = title.to_owned();
    tree.children[2].value = Some("ana@example.com".to_owned());
    let windows = platform.windows().unwrap();
    let mail = windows.into_iter().find(|window| window.handle == MAIL);
    platform.set_window(mail.unwrap(), tree);
}

#[test]
fn an_open_answers_with_the_window_it_brought_and_the_next_act_needs_no_observe() {
    let (mut holder, mut platform, added) = opened(&limits(|_| {}));
    let added = added.unwrap();
    assert!(
        added.starts_with("snapshot 1\nwindow 103 \"mail\" "),
        "{added}"
    );
    assert!(added.ends_with("\n #8 text \"2 messages\""), "{added}");
    let (result, added) = act(&mut holder, &mut platform, 1, "click #7");
    assert_eq!((result.done, result.stopped), (1, None));
    let holds = "snapshot 1 still holds: the window reads as before";
    assert_eq!(added.as_deref(), Some(holds));
}

#[test]
fn the_window_an_open_brought_may_be_changed_for_another_until_a_line_ran_on_it() {
    let one = limits(|limits| limits.session_windows = 1);
    let (mut holder, mut platform, _) = opened(&one);
    platform.set_window(window(105, "paint", "Paint"), bare("Paint"));
    // The caller names the same one, and then another.
    assert_eq!(observe(&mut holder, &mut platform, "mail"), Ok(2));
    assert_eq!(observe(&mut holder, &mut platform, "paint"), Ok(3));
    assert!(holder.status().starts_with(&format!("{OWN}\nwindow 105 ")));
    // Now it is the one the caller chose.
    let bound = observe(&mut holder, &mut platform, "mail");
    assert_eq!(bound, Err(ErrorCode::Refused));

    let (mut holder, mut platform, _) = opened(&one);
    platform.set_window(window(105, "paint", "Paint"), bare("Paint"));
    act(&mut holder, &mut platform, 1, "click #7");
    let bound = observe(&mut holder, &mut platform, "paint");
    assert_eq!(bound, Err(ErrorCode::Refused));
}

#[test]
fn an_open_that_brings_no_window_in_time_adds_nothing_and_binds_none() {
    let mut platform = machine();
    platform.set_installed(&["Slow App"]);
    let mut holder = holder(&limits(|_| {}));
    let (result, added) = act(&mut holder, &mut platform, 0, "open \"Slow App\"");
    assert_eq!((result.done, added), (1, None));
    assert!(holder.status().contains("\nwindow none\n"));
}

#[test]
fn a_wait_or_another_open_leaves_the_window_on_trial() {
    let config = limits(|_| {});
    for lines in ["wait 1", "open \"Mail\""] {
        let (mut holder, mut platform, _) = opened(&config);
        platform.set_window(window(105, "paint", "Paint"), bare("Paint"));
        let (result, _) = act(&mut holder, &mut platform, 1, lines);
        assert_eq!((result.done, result.stopped), (1, None));
        assert_eq!(observe(&mut holder, &mut platform, "paint"), Ok(2));
    }
}

#[test]
fn a_window_on_trial_that_went_is_let_go_and_the_session_begins_anew() {
    let (mut holder, mut platform, _) = opened(&limits(|_| {}));
    platform.close(MAIL);
    let (_, added) = act(&mut holder, &mut platform, 1, "wait 1");
    let gone = "the window was not read: stale_ref: ";
    assert!(added.as_ref().unwrap().starts_with(gone), "{added:?}");
    // As `status` says then: `act` with snapshot 0.
    assert!(holder.status().starts_with(&format!("{OWN}{BEGIN}\n")));
    let again = holder.act(&mut platform, 0, "open \"Mail\"").unwrap();
    assert_eq!((again.done, again.stopped), (1, None));

    // It can also go between two calls.
    let (mut holder, mut platform, _) = opened(&limits(|_| {}));
    platform.close(MAIL);
    platform.set_window(window(105, "paint", "Paint"), bare("Paint"));
    assert_eq!(observe(&mut holder, &mut platform, "paint"), Ok(2));
}

/// A server on the agent's own desktop whose sleeps move the clock of a
/// desktop that is empty until "Mail" shows a window of `app` after
/// `after`.
fn slow(config: &Config, app: &str, after: u64) -> (Holder, FakePlatform) {
    let (mut platform, mut holder) = (FakePlatform::new(), holder(config));
    platform.set_installed(&["Mail"]);
    platform.set_program("Mail", "mail");
    platform.starts_empty();
    let shown = window(105, app, "Inbox");
    platform.set_window_after(Duration::from_millis(after), shown, bare("Inbox"));
    let session = holder.session().unwrap().with_pause(platform.sleeper());
    holder.own.opening = Some(session.with_clock(platform.clock()));
    (holder, platform)
}

#[test]
fn a_window_that_is_slow_to_come_is_waited_for_and_the_only_one_is_taken() {
    let config = limits(|limits| limits.settle_most_millis = 1000);
    // By the name it was opened by, or by being the only window there.
    for app in ["mail", "host"] {
        let (mut holder, mut platform) = slow(&config, app, 400);
        let (_, added) = act(&mut holder, &mut platform, 0, "open \"Mail\"");
        let first = format!("snapshot 1\nwindow 105 \"{app}\" \"Inbox\"");
        assert!(added.unwrap().starts_with(&first));
    }
}

#[test]
fn it_is_waited_for_no_longer_than_one_wait_line_may_take() {
    let config = limits(|limits| (limits.settle_most_millis, limits.wait_millis) = (1000, 200));
    let (mut holder, mut platform) = slow(&config, "mail", 400);
    let (_, added) = act(&mut holder, &mut platform, 0, "open \"Mail\"");
    assert_eq!(
        (added, platform.slept()),
        (None, Duration::from_millis(200))
    );
}

/// The person presses the stop key twice, as one look at it reports.
fn stop(platform: &mut FakePlatform) {
    let now = Instant::now();
    platform.press(&[now, now + Duration::from_millis(300)]);
}

#[test]
fn a_stop_while_the_window_is_waited_for_or_read_is_said_and_kept() {
    let said = |added: Option<String>, holder: &Holder| {
        let added = added.unwrap();
        assert!(
            added.starts_with("the window was not read: refused: "),
            "{added}"
        );
        assert!(holder.status().contains("\nstopped by the person"));
    };
    let config = limits(|_| {});
    let (mut holder, mut platform) = slow(&config, "mail", 400);
    let result = holder.act(&mut platform, 0, "open \"Mail\"").unwrap();
    stop(&mut platform);
    said(holder.after(&mut platform, &result, None), &holder);

    let (mut holder, mut platform, _) = opened(&config);
    let result = holder.act(&mut platform, 1, "click #7").unwrap();
    stop(&mut platform);
    said(holder.after(&mut platform, &result, None), &holder);
}

#[test]
fn a_line_that_failed_once_it_acted_is_followed_by_the_window_too() {
    let holds = "snapshot 1 still holds: the window reads as before";
    let mut began = 0;
    // Each call of the line to the platform fails once, before it acts and
    // as it does.
    for calls in 0..12 {
        let (mut holder, mut platform, _) = opened(&limits(|_| {}));
        platform.fail_after(calls, Error::new(ErrorCode::Io, "no answer"));
        let (result, added) = act(&mut holder, &mut platform, 1, "click #7");
        if result.done == 0 {
            assert_eq!(added.as_deref(), result.began.then_some(holds), "{calls}");
            began += u32::from(result.began);
        }
    }
    assert!(began > 0);
}

#[test]
fn a_window_that_says_too_little_is_owed_a_picture() {
    let mut config = limits(|_| {});
    for (few, owed) in [(1, false), (50, true)] {
        config.screenshot.few_elements = few;
        let (mut holder, ..) = opened(&config);
        assert_eq!(holder.owes_picture(), owed);
    }
}

#[test]
fn a_changed_window_comes_with_its_new_title_and_number() {
    let (mut holder, mut platform, _) = opened(&limits(|_| {}));
    change("Drafts", &mut platform);
    let (_, added) = act(&mut holder, &mut platform, 1, "click #7");
    let added = added.unwrap();
    assert!(
        added.starts_with("snapshot 2\nwindow 103 \"mail\" \"Drafts\""),
        "{added}"
    );
    assert!(
        added.contains("\n #4 field \"To\"=\"ana@example.com\""),
        "{added}"
    );
    assert!(holder.status().contains("\"Drafts\""));
    // The refs of the old number are as old as after an `observe`.
    let stale = holder.act(&mut platform, 1, "click #7").unwrap_err();
    assert_eq!(stale.code, ErrorCode::StaleRef);
}

#[test]
fn a_window_in_which_only_the_focus_moved_is_said_to_be_early() {
    let (mut holder, mut platform, _) = opened(&limits(|_| {}));
    let mut tree = platform.snapshot(MAIL).unwrap();
    tree.children[2].state.focused = false;
    tree.children[0].state.focused = true;
    let mut windows = platform.windows().unwrap().into_iter();
    let mail = windows.find(|window| window.handle == MAIL);
    platform.set_window(mail.unwrap(), tree);
    let said = act(&mut holder, &mut platform, 1, "click #7").1.unwrap();
    assert!(said.contains(&format!("\n{EARLY}\n")), "{said}");
    change("Drafts", &mut platform);
    let said = act(&mut holder, &mut platform, 2, "click #7").1;
    assert!(!said.unwrap().contains("early"));
}

#[test]
fn of_a_window_longer_than_the_setting_only_what_is_new_is_added() {
    let (mut holder, mut platform, added) = opened(&limits(|limits| limits.act_window_chars = 200));
    // There is no list before the first one, so that is whole.
    assert!(added.unwrap().ends_with("\n #8 text \"2 messages\""));
    let title = platform.snapshot(MAIL).unwrap().name;
    change(&title, &mut platform);
    let (_, added) = act(&mut holder, &mut platform, 1, "click #7");
    let added = added.unwrap();
    let to = "\nsince snapshot 1: 0 new, 1 changed, 0 gone; the other 7 read as before, with the \
              same numbers\nchanged #4 field \"To\"=\"ana@example.com\"";
    assert!(added.contains(to), "{added}");
}

#[test]
fn the_setting_leaves_the_window_out_and_a_batch_that_did_nothing_adds_none() {
    let (mut holder, mut platform, added) = opened(&limits(|limits| limits.act_window_chars = 0));
    assert_eq!(added, None);
    assert_eq!(observe(&mut holder, &mut platform, "mail"), Ok(1));

    let (mut holder, mut platform, _) = opened(&limits(|_| {}));
    // The first line is refused before it reaches the app.
    let (result, added) = act(&mut holder, &mut platform, 1, "focus #8");
    assert_eq!((result.done, added), (0, None));
}

#[test]
fn a_window_that_closed_is_said_and_the_lines_still_ran() {
    let (mut holder, mut platform, _) = opened(&limits(|_| {}));
    let result = holder.act(&mut platform, 1, "click #7").unwrap();
    platform.close(MAIL);
    let added = holder.after(&mut platform, &result, None).unwrap();
    assert!(
        added.starts_with("the window was not read: stale_ref: "),
        "{added}"
    );
}

/// Runs `lines` as the tool `act` does with `text`: what it adds.
fn held(holder: &mut Holder, platform: &mut FakePlatform, lines: &str, text: &str) -> String {
    let result = holder.act(platform, 1, lines).unwrap();
    holder.after(platform, &result, Some(text)).unwrap()
}

/// The window itself does not say which rows were not searched, whether it
/// changed or not.
#[test]
fn a_text_no_element_holds_comes_with_the_rows_that_were_not_searched() {
    let (mut holder, mut platform, _) = opened(&limits(|_| {}));
    let mut tree = platform.snapshot(MAIL).unwrap();
    tree.children[3].state.rows_unread = true;
    let windows = platform.windows().unwrap();
    let mail = windows.into_iter().find(|window| window.handle == MAIL);
    platform.set_window(mail.unwrap(), tree);
    let hint = "rows not searched, as the app has not loaded them, in #5 list \"Messages\": \
                `scroll` #5 and search again";
    let changed = held(&mut holder, &mut platform, "click #7", "nowhere");
    let said =
        format!("\nno element holds the text\n{hint}\nsince snapshot 1: changed #5\n#1 window ");
    assert!(changed.contains(&said), "{changed}");
    let result = holder.act(&mut platform, 2, "click #7").unwrap();
    let same = holder.after(&mut platform, &result, Some("nowhere"));
    let holds = "snapshot 2 still holds: no element holds the text, and the window reads as before";
    assert_eq!(same, Some(format!("{holds}\n{hint}")));
}

#[test]
fn a_text_is_answered_with_the_elements_that_hold_it_under_a_number_that_is_good() {
    let (mut holder, mut platform, _) = opened(&limits(|_| {}));
    // Nothing changed, and it is said all the same.
    let same = held(&mut holder, &mut platform, "click #7", "ANA");
    let ana = "#7 listitem \"Hello from Ana\" click";
    assert_eq!(same, format!("snapshot 1 still holds\n{ana}"));
    change("Drafts", &mut platform);
    let changed = held(&mut holder, &mut platform, "click #7", "ana");
    let to = "#4 field \"To\"=\"ana@example.com\" focused set focus";
    let window = "window 103 \"mail\" \"Drafts\" focused";
    assert_eq!(changed, format!("snapshot 2\n{window}\n{to}\n{ana}"));
    let next = holder.act(&mut platform, 2, "set #4 \"bo\"").unwrap();
    assert_eq!((next.done, next.stopped), (1, None));
}

#[test]
fn a_text_no_element_holds_and_a_line_that_stopped_are_answered_as_without_it() {
    let (mut holder, mut platform, _) = opened(&limits(|_| {}));
    change("Drafts", &mut platform);
    // Said in so many words, before the window.
    let none = held(&mut holder, &mut platform, "click #7", "nowhere");
    assert!(none.contains("\nno element holds the text\n"), "{none}");
    assert!(none.ends_with("\n #8 text \"2 messages\""), "{none}");
    let result = holder.act(&mut platform, 2, "click #7").unwrap();
    let none = holder.after(&mut platform, &result, Some("nowhere"));
    let same = "snapshot 2 still holds: no element holds the text, and the window reads as before";
    assert_eq!(none.as_deref(), Some(same));
    let config = limits(|limits| limits.name_millis = 0);
    let (mut holder, mut platform, _) = opened(&config);
    let stopped = held(&mut holder, &mut platform, "click \"Bo\"", "ana");
    let holds = "snapshot 1 still holds: the window reads as before";
    assert_eq!(stopped, holds);
}

/// A browser whose page did not come holds none of it, and says so once,
/// also where the window itself is left out of the answer.
#[test]
fn a_text_no_element_holds_comes_with_the_page_that_was_not_there() {
    let hint = "no web page is listed, only the frame of the browser: ";
    for (chars, listed) in [(4000, true), (0, false)] {
        let config = limits(|limits| limits.act_window_chars = chars);
        let (mut holder, mut platform, _) = opened(&config);
        let number = observe(&mut holder, &mut platform, "mail").unwrap();
        let mut tree = platform.snapshot(MAIL).unwrap();
        tree.state.page_unread = true;
        let windows = platform.windows().unwrap();
        let mail = windows.into_iter().find(|window| window.handle == MAIL);
        platform.set_window(mail.unwrap(), tree);

        let result = holder.act(&mut platform, number, "click #7").unwrap();
        let none = (holder.after(&mut platform, &result, Some("nowhere"))).unwrap();
        assert!(none.contains("\nno element holds the text\n"), "{none}");
        assert_eq!(none.matches(hint).count(), 1, "{none}");
        assert_eq!(none.contains("\n #8 text "), listed, "{none}");
        let number = number + 1;
        let result = holder.act(&mut platform, number, "click #7").unwrap();
        let none = (holder.after(&mut platform, &result, Some("nowhere"))).unwrap();
        let same = format!(
            "snapshot {number} still holds: no element holds the text, and the window reads as \
             before\n{hint}"
        );
        assert!(none.starts_with(&same), "{none}");
    }
}
