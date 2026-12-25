//! What an MCP caller is told in auto mode: how each line ran, whether the
//! session may use real input, and what a pause holds.

use std::time::Duration;

use offhand_core::config::{Allow, Config, Drive, Safety};
use offhand_core::desktop::Desktop;
use offhand_core::modes::Mode;
use offhand_core::platform::fake::{FakePlatform, Received};
use offhand_core::platform::{Answer, ElementAction, ElementHandle};
use serde_json::json;

use super::Holder;
use crate::mcp::test_client::{act, calls_on, observe_mail};
use crate::test_desktop::desktop;

/// A text that must stay out of every status.
const TYPED: &str = "secret-typed";

/// A config with `allow`, whose waits a test does not feel.
fn config(allow: Allow) -> Config {
    Config {
        drive: Drive {
            allow,
            pause_grace_millis: 0,
            pause_quiet_millis: 20,
            ..Drive::default()
        },
        safety: Safety {
            stop_millis: 50,
            ..Safety::default()
        },
        ..Config::default()
    }
}

/// The lines of `status` between the mode line and the window's.
fn said(status: &str) -> String {
    let (_, rest) = status.split_once('\n').unwrap();
    let (before, _) = rest.split_once("window ").unwrap();
    before.to_owned()
}

/// `status` before and after `lines` ran in auto mode with `allow`.
fn statuses(platform: &mut FakePlatform, allow: Allow, lines: &str) -> [String; 2] {
    let script = [
        observe_mail(),
        ("status", json!({})),
        act(1, lines),
        ("status", json!({})),
    ];
    let out = calls_on(Ok(platform), Mode::Auto, &config(allow), &script);
    for (status, _) in [&out[1], &out[3]] {
        assert!(status.starts_with("mode auto on the person's desktop\n"));
        assert!(!status.contains(TYPED), "{status}");
    }
    [said(&out[1].0), said(&out[3].0)]
}

#[test]
fn status_says_whether_real_input_is_allowed_asked_for_or_refused() {
    let real = format!("type \"{TYPED}\"");
    let always = "real input allowed (drive.allow = \"always\")\n";
    let told = statuses(&mut desktop(), Allow::Always, &real);
    assert_eq!(told, [always, always]);
    let never = "real input refused (drive.allow = \"never\")\n";
    let told = statuses(&mut desktop(), Allow::Never, &real);
    assert_eq!(told, [never, never]);

    let ask = "real input asked for: the person is asked once, before the first line that needs \
               it (drive.allow = \"ask\")\n";
    // A line that runs behind leaves the question for later.
    let told = statuses(&mut desktop(), Allow::Ask, "click #7");
    assert_eq!(told, [ask, ask]);
    for (answer, then) in [
        (
            Answer::Yes,
            "real input allowed by the person until this session ends\n",
        ),
        (
            Answer::No,
            "real input refused until this session ends: the person at the machine said no to it\n",
        ),
    ] {
        let mut platform = desktop();
        platform.answer(answer);
        assert_eq!(statuses(&mut platform, Allow::Ask, &real), [ask, then]);
    }
}

#[test]
fn only_auto_on_the_persons_desktop_says_it() {
    let config = config(Allow::Always);
    for mode in [Mode::DryRun, Mode::Background, Mode::Auto, Mode::Drive] {
        let holder = Holder::new(mode, &config).unwrap();
        let shown = holder.status().contains("\nreal input ");
        assert_eq!(shown, mode == Mode::Auto, "{mode:?}");
    }
    let holder = Holder::new(Mode::Auto, &config).unwrap();
    let holder = holder.on_desktop(Some(Desktop::Own), Desktop::Person);
    let status = holder.unwrap().status();
    assert!(!status.contains("\nreal input "), "{status}");
}

#[test]
fn act_says_how_each_line_ran_and_a_refused_line_says_what_to_do() {
    let lines = "click #7\ntype \"hi\"\nclick #6";
    let mut platform = desktop();
    let script = [observe_mail(), act(1, lines)];
    let out = calls_on(
        Ok(&mut platform),
        Mode::Auto,
        &config(Allow::Always),
        &script,
    );
    assert!(!out[1].1, "{out:?}");
    let begins = "ran 3 lines\nbehind: lines 1, 3; with real input: line 2\n";
    assert!(out[1].0.starts_with(begins), "{out:?}");

    // The setting keeps the second line off, and what ran is said.
    let mut platform = desktop();
    let out = calls_on(
        Ok(&mut platform),
        Mode::Auto,
        &config(Allow::Never),
        &script,
    );
    assert!(out[1].1, "{out:?}");
    let begins = "ran 1 line\nline 2 stopped the batch: needs_drive: ";
    assert!(out[1].0.starts_with(begins), "{out:?}");
    assert!(
        out[1].0.contains("Tell the person, and do not try"),
        "{out:?}"
    );
    assert!(
        out[1].0.contains("\ndropped 1 line\nbehind: line 1\n"),
        "{out:?}"
    );
    let press = Received::Action(ElementHandle(7), ElementAction::Press);
    assert_eq!(platform.received(), [press]);
}

#[test]
fn a_pause_says_what_it_holds_and_only_its_refusals_name_unpause() {
    const ADVICE: &str = "the tool unpause lifts the pause";
    let mut platform = desktop();
    // They take the mouse before the first line posts.
    platform.person().acts_after(0, Duration::ZERO);
    let script = [
        observe_mail(),
        act(1, "type \"hi\""),
        ("status", json!({})),
        act(1, "wait 5\nclick #7"),
        act(1, "click #99"),
        act(1, "type \"hi\""),
        ("unpause", json!({})),
        act(1, "type \"hi\""),
    ];
    let config = config(Allow::Always);
    let out = calls_on(Ok(&mut platform), Mode::Auto, &config, &script);
    assert!(out[1].1 && out[1].0.contains(ADVICE), "{out:?}");
    let paused = "\npaused by the person's own mouse or keyboard, by input another program \
                  posted, or because neither can be watched: no real input, no focus and no line \
                  on the window while it is in front, and any other line still runs; unpause \
                  lifts it when the person says so";
    assert!(out[2].0.ends_with(paused), "{out:?}");
    // The window is in front: nothing is done to it, and a wait goes on.
    let ran = "ran 1 line\nline 2 stopped the batch: refused: ";
    assert!(out[3].1 && out[3].0.starts_with(ran), "{out:?}");
    assert!(out[3].0.contains(ADVICE), "{out:?}");
    // A line that stopped for a reason of its own does not name the tool.
    assert!(out[4].1 && !out[4].0.contains(ADVICE), "{out:?}");
    assert!(out[5].1 && out[5].0.contains(ADVICE), "{out:?}");
    assert_eq!(out[6], ("unpaused".to_owned(), false));
    let ran = "ran 1 line\nwith real input: line 1\n";
    assert!(!out[7].1 && out[7].0.starts_with(ran), "{out:?}");
}
