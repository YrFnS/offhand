use std::time::{Duration, Instant};

use offhand_core::actions::Key;
use offhand_core::config::{Config, Limits, Safety};
use offhand_core::error::{Error, ErrorCode};
use offhand_core::modes::Mode;
use offhand_core::perception::Filter;
use offhand_core::platform::fake::{FakePlatform, Received};
use offhand_core::platform::{
    Answer, ElementAction, ElementHandle, InputEvent, Platform, RawElement, Window, WindowHandle,
};
use serde_json::json;

use super::holder::Holder;
use super::test_client::{
    BACKGROUND, act, acted, calls, calls_on, failed, holds, observe_mail, passed,
};
use crate::args::Pick;
use crate::test_desktop::{bare, desktop, window};

#[test]
fn the_first_window_observed_is_the_sessions_window_for_good() {
    let notes = "window 101 \"notepad\" \"notes.txt - Notepad\"";
    let bound = format!(
        "refused: this session is bound to the {notes}; another window needs another offhand mcp server"
    );
    let out = calls(
        &mut desktop(),
        BACKGROUND,
        &[
            ("observe", json!({ "window": 101 })),
            // The bound window, though the mail window has the keyboard.
            ("observe", json!({})),
            // The bound window by another name.
            ("observe", json!({ "title": "NOTES" })),
            ("observe", json!({ "app": "mail" })),
            ("observe", json!({ "window": 102 })),
            ("status", json!({})),
        ],
    );
    let listed = format!("{notes}\n#1 window \"notes.txt - Notepad\"");
    assert_eq!(out[0], passed(&format!("snapshot 1\n{listed}")));
    assert_eq!(out[1], passed(&format!("snapshot 2\n{listed}")));
    assert_eq!(out[2], passed(&format!("snapshot 3\n{listed}")));
    assert_eq!(out[3], failed(&bound));
    assert_eq!(out[4], failed(&bound));
    let status = format!("mode background on the person's desktop\n{notes}\nsnapshot 3\nrunning");
    assert_eq!(out[5], passed(&status));
}

#[test]
fn a_first_read_that_fails_binds_no_window() {
    let mut platform = desktop();
    let mut holder = Holder::new(BACKGROUND, &Config::default()).unwrap();
    let all = Filter::default();
    let notes = window(101, "notepad", "notes.txt - Notepad");
    // The window is chosen and, after a look at the stop key, its read fails.
    platform.fail_after(1, Error::new(ErrorCode::PermissionMissing, "no access"));
    let error = holder.read(&mut platform, &notes, &all).unwrap_err();
    assert_eq!(error.code, ErrorCode::PermissionMissing);
    let unbound = "mode background on the person's desktop\nwindow none\nsnapshot none\nrunning";
    assert_eq!(holder.status(), unbound);

    // So another window can still become the session's window.
    let mail = Pick::App("mail".to_owned());
    let (number, text, _) = holder.observe(&mut platform, &mail, &all).unwrap();
    assert_eq!(number, 1);
    assert!(text.starts_with("window 103 "), "{text}");

    // A later read that fails leaves the session with its window.
    platform.fail_after(1, Error::new(ErrorCode::PermissionMissing, "no access"));
    let mail = window(103, "mail", "Inbox");
    holder.read(&mut platform, &mail, &all).unwrap_err();
    assert!(holder.status().contains("\nwindow 103 "));
    let error = holder.observe(&mut platform, &Pick::Handle(notes.handle), &all);
    assert_eq!(error.unwrap_err().code, ErrorCode::Refused);
}

#[test]
fn a_first_observe_that_fails_binds_no_window() {
    let out = calls(
        &mut desktop(),
        BACKGROUND,
        &[
            ("observe", json!({ "window": 101, "within": 99 })),
            ("status", json!({})),
            observe_mail(),
        ],
    );
    assert_eq!(
        out[0],
        failed("invalid_args: the snapshot has no element #99")
    );
    assert!(out[1].0.contains("\nwindow none\n"), "{out:?}");
    assert!(out[2].0.starts_with("snapshot 1\nwindow 103 "), "{out:?}");
}

#[test]
fn choosing_a_window_fails_in_words_an_mcp_caller_can_use() {
    let out = calls(
        &mut desktop(),
        BACKGROUND,
        &[
            ("observe", json!({ "app": "notepad" })),
            ("observe", json!({ "title": "paint" })),
            ("observe", json!({ "window": 999 })),
        ],
    );
    let several = "invalid_args: more than one window belongs to the app `notepad`: 101, 102; \
                   pass one of these handles as `window`";
    assert_eq!(out[0], failed(several));
    assert_eq!(
        out[1],
        failed("invalid_args: no window has `paint` in its title")
    );
    assert_eq!(out[2], failed("invalid_args: no window has the handle 999"));
}

#[test]
fn act_runs_the_lines_through_the_session() {
    let mut platform = desktop();
    let lines = "set #4 \"ana@example.com\"\n\nclick #7";
    let out = calls(&mut platform, BACKGROUND, &[observe_mail(), act(1, lines)]);
    assert_eq!(out[1], acted("ran 2 lines"));
    let set = ElementAction::SetValue("ana@example.com".to_owned());
    assert_eq!(
        platform.received(),
        [
            Received::Action(ElementHandle(4), set),
            Received::Action(ElementHandle(7), ElementAction::Press),
        ]
    );
}

#[test]
fn dry_run_checks_the_lines_and_does_nothing() {
    let mut platform = desktop();
    let out = calls(
        &mut platform,
        Mode::DryRun,
        &[
            observe_mail(),
            act(1, "click #7"),
            act(1, "click #7\nfocus #8"),
        ],
    );
    assert_eq!(out[1], passed("would run 1 line"));
    let stopped = "would run 1 line\nline 2 stopped the batch: unsupported: #8 cannot take focus\ndropped 0 lines";
    assert_eq!(out[2], failed(stopped));
    assert!(platform.received().is_empty());
}

#[test]
fn act_before_any_observe_is_a_stale_ref() {
    let mut platform = desktop();
    let out = calls(
        &mut platform,
        BACKGROUND,
        &[act(0, "wait 1"), act(1, "click #7")],
    );
    let stale = failed("stale_ref: no snapshot is current; observe first");
    assert_eq!(out, [stale.clone(), stale]);
    assert!(platform.received().is_empty());
}

#[test]
fn act_with_a_stale_snapshot_number_runs_nothing() {
    let mut platform = desktop();
    let out = calls(
        &mut platform,
        BACKGROUND,
        &[observe_mail(), ("observe", json!({})), act(1, "click #7")],
    );
    let stale = "stale_ref: snapshot 1 is not the current one (2); observe again";
    assert_eq!(out[2], failed(stale));
    assert!(platform.received().is_empty());
}

#[test]
fn a_line_the_gate_stops_reaches_the_caller_and_not_the_platform() {
    let mut platform = desktop();
    let config = Config {
        safety: Safety {
            confirm_millis: 250,
            ..Safety::default()
        },
        ..Config::default()
    };
    let calls = [observe_mail(), act(1, "click #2\nclick #7")];
    let out = calls_on(Ok(&mut platform), BACKGROUND, &config, &calls);
    // Nobody at the fake machine answers the question.
    let stopped = "ran 0 lines\nline 1 stopped the batch: needs_confirm: Nobody at the machine answered within 250 ms. The line was stopped for: \"Send\" matches the risk word `send`. Tell the person, and do not try to reach the same end another way.\ndropped 1 line";
    assert_eq!(out[1], failed(stopped));
    assert!(platform.received().is_empty());
    let [(question, wait)] = platform.asked() else {
        panic!("the person is asked once");
    };
    assert!(question.contains("Command: click #2\n"), "{question}");
    assert_eq!(wait.as_millis(), 250, "the wait comes from the config");
}

#[test]
fn a_line_the_person_approves_runs() {
    let mut platform = desktop();
    platform.answer(Answer::Yes);
    let out = calls(
        &mut platform,
        BACKGROUND,
        &[observe_mail(), act(1, "click #2")],
    );
    assert_eq!(out[1], acted("ran 1 line"));
    assert_eq!(platform.received().len(), 1);
}

#[test]
fn a_batch_reports_where_it_stopped_and_what_it_dropped() {
    let mut platform = desktop();
    let lines = "click #7\nfocus #8\nwait 1\nwait 1";
    let out = calls(&mut platform, BACKGROUND, &[observe_mail(), act(1, lines)]);
    let stopped = "ran 1 line\nline 2 stopped the batch: unsupported: #8 cannot take focus\ndropped 2 lines\nno screen change seen in 3 looks";
    assert_eq!(out[1], failed(&format!("{stopped}{}", holds(1))));
    assert_eq!(platform.received().len(), 1);
}

#[test]
fn the_batch_limit_comes_from_the_config() {
    let config = Config {
        limits: Limits {
            batch_lines: 1,
            ..Limits::default()
        },
        ..Config::default()
    };
    let calls = [observe_mail(), act(1, "wait 1\nwait 1")];
    let out = calls_on(Ok(&mut desktop()), BACKGROUND, &config, &calls);
    let over = "invalid_command: the batch holds more than 1 commands";
    assert_eq!(out[1], failed(over));
}

#[test]
fn stop_refuses_observe_and_act_until_resume() {
    let mut platform = desktop();
    let stopped = failed("refused: the session is stopped; the tool resume lifts the stop");
    let out = calls(
        &mut platform,
        BACKGROUND,
        &[
            observe_mail(),
            ("stop", json!({})),
            ("observe", json!({})),
            act(1, "click #7"),
            ("status", json!({})),
            ("stop", json!({})),
            ("resume", json!({})),
            act(1, "click #7"),
            ("observe", json!({})),
            ("resume", json!({})),
        ],
    );
    assert_eq!(out[1], passed("stopped"));
    assert_eq!(out[2], stopped);
    assert_eq!(out[3], stopped);
    assert!(
        out[4]
            .0
            .ends_with("\nsnapshot 1\nstopped by the caller; resume lifts it")
    );
    assert_eq!(out[5], passed("stopped"));
    assert_eq!(out[6], passed("resumed"));
    // The snapshot from before the stop is still the current one.
    assert_eq!(out[7], acted("ran 1 line"));
    assert!(out[8].0.starts_with("snapshot 2\n"), "{out:?}");
    assert_eq!(out[9], passed("resumed"));
    assert_eq!(platform.received().len(), 1);
}

#[test]
fn the_persons_stop_is_for_good_and_no_tool_lifts_it() {
    let (mut platform, now, all) = (desktop(), Instant::now(), Filter::default());
    let mut holder = Holder::new(BACKGROUND, &Config::default()).unwrap();
    let mail = Pick::App("mail".to_owned());
    holder.observe(&mut platform, &mail, &all).unwrap();
    // The watch began with that observe; the person presses after it.
    platform.press(&[now, now + Duration::from_millis(300)]);
    let seen = holder.act(&mut platform, 1, "click #7\nclick #7").unwrap();
    let said = "the person at the machine stopped the session with the stop key (esc); it runs nothing more";
    assert_eq!(seen.stopped.unwrap().error.message, said);
    let status = "\nstopped by the person at the machine; only restarting the server continues";
    let refused = Error::new(
        ErrorCode::Refused,
        "the person at the machine stopped the session with the stop key; no tool lifts that stop, and only restarting the server continues",
    );
    let lifts: [fn(&mut Holder); 3] = [Holder::resume, Holder::stop, Holder::resume];
    for lift in lifts {
        lift(&mut holder);
        assert!(holder.status().ends_with(status), "{}", holder.status());
        let read = holder.observe(&mut platform, &mail, &all).unwrap_err();
        let acted = holder.act(&mut platform, 1, "click #7").unwrap_err();
        assert_eq!((&read, &acted), (&refused, &refused));
    }
    assert!(platform.received().is_empty());
}

#[test]
fn status_before_any_observe_names_no_window() {
    let out = calls(&mut desktop(), Mode::DryRun, &[("status", json!({}))]);
    let status = "mode dry-run on the person's desktop\nwindow none\nsnapshot none\nrunning";
    assert_eq!(out, [passed(status)]);
}

/// A fake that keeps a real platform's word on window handles: a handle
/// names the window that was listed under it, and reading it fails with
/// `stale_ref` once another window has it, until a new listing gives it
/// out again. The app stands in for the process that made the window.
struct Relisting {
    fake: FakePlatform,
    listed: Vec<Window>,
}

impl Relisting {
    fn still_listed(&mut self, window: WindowHandle) -> Result<(), Error> {
        let app = |windows: &[Window]| {
            let found = windows.iter().find(|listed| listed.handle == window);
            found.map(|listed| listed.app.clone())
        };
        let (listed, now) = (app(&self.listed), app(&self.fake.windows()?));
        if listed.is_some() && listed == now {
            return Ok(());
        }
        let gone = format!("no window has the handle {}", window.0);
        Err(Error::new(ErrorCode::StaleRef, gone))
    }
}

impl Platform for Relisting {
    fn windows(&mut self) -> Result<Vec<Window>, Error> {
        self.listed = self.fake.windows()?;
        Ok(self.listed.clone())
    }

    fn snapshot(&mut self, window: WindowHandle) -> Result<RawElement, Error> {
        self.still_listed(window)?;
        self.fake.snapshot(window)
    }

    fn focused(&mut self, window: WindowHandle) -> Result<Option<RawElement>, Error> {
        self.still_listed(window)?;
        self.fake.focused(window)
    }

    fn element(&mut self, element: ElementHandle) -> Result<RawElement, Error> {
        self.fake.element(element)
    }

    fn act(&mut self, element: ElementHandle, action: &ElementAction) -> Result<(), Error> {
        self.fake.act(element, action)
    }

    fn input(&mut self, event: &InputEvent) -> Result<(), Error> {
        self.fake.input(event)
    }

    fn confirm(&mut self, question: &str, wait: Duration) -> Result<Answer, Error> {
        self.fake.confirm(question, wait)
    }

    fn presses(&mut self, key: Key) -> Result<Vec<Instant>, Error> {
        self.fake.presses(key)
    }
}

#[test]
fn a_new_window_with_the_bound_windows_handle_is_not_the_sessions_window() {
    let mut platform = Relisting {
        fake: desktop(),
        listed: Vec::new(),
    };
    let mut holder = Holder::new(BACKGROUND, &Config::default()).unwrap();
    let all = Filter::default();
    let notes = Pick::Handle(WindowHandle(101));
    holder.observe(&mut platform, &notes, &all).unwrap();
    // The session's window is read again while it is the same window.
    let (number, ..) = holder
        .observe(&mut platform, &Pick::Keyboard, &all)
        .unwrap();
    assert_eq!(number, 2);

    // It closes, and the OS gives its handle to a window of another app.
    let bank = window(101, "bank", "Transfer");
    platform.fake.set_window(bank, bare("Transfer"));
    for pick in [Pick::Keyboard, notes, Pick::App("bank".to_owned())] {
        let error = holder.observe(&mut platform, &pick, &all).unwrap_err();
        assert_eq!(error.code, ErrorCode::StaleRef, "{pick:?}");
        assert_eq!(error.message, "no window has the handle 101");
    }
    let still = "mode background on the person's desktop\nwindow 101 \"notepad\" \"notes.txt - \
                 Notepad\"\nsnapshot 2\nrunning";
    assert_eq!(holder.status(), still);
}
