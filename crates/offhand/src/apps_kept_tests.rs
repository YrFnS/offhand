//! What the commands and the MCP tools say while the `[apps]` settings keep
//! an app from the agent.

use std::fs;

use offhand_core::config::Config;
use offhand_core::desktop::Desktop;
use offhand_core::modes::Mode;
use offhand_core::platform::keep;
use serde_json::json;

use crate::agents_tests::Scratch;
use crate::mcp::test_client::{act, calls_on};
use crate::test_desktop::{desktop, window};

#[test]
fn no_tool_reads_names_or_opens_an_app_that_is_kept_out() {
    let config = Config::from_toml("[apps]\nhidden = ['Mail']").unwrap();
    let mut fake = desktop();
    fake.set_installed(&["Mail"]);
    let mut platform = keep(Box::new(fake), &config.apps);
    let calls = [
        ("observe", json!({ "app": "mail" })),
        ("observe", json!({ "title": "Inbox" })),
        // A client may have the handle of the mail window from before.
        ("observe", json!({ "window": 103 })),
        ("observe", json!({ "app": "mail", "screenshot": true })),
        ("observe", json!({ "window": 101 })),
        act(1, "open \"mail\""),
    ];
    let mut out = calls_on(Ok(platform.as_mut()), Mode::Drive, &config, &calls);
    assert!(out[..4].iter().all(|(_, failed)| *failed), "{out:?}");
    assert!(!out[4].1, "{out:?}");
    let refused = "`mail` was not opened: the setting apps.hidden";
    assert!(out[5].1 && out[5].0.contains(refused), "{out:?}");

    let listed = crate::windows::run(&config.limits, platform.as_mut()).unwrap();
    assert!(listed.0.contains("notes.txt - Notepad"), "{}", listed.0);
    out.push((format!("{}{}", listed.0, listed.1), false));
    // The title of the window and the sender of a mail are in no answer.
    for (text, _) in &out {
        let of_mail = text.contains("Inbox (2)") || text.contains("Ana");
        assert!(!of_mail, "{text}");
    }
}

/// The lines that find a window or an element themselves say of a kept out app
/// what they say of one that is not there.
#[test]
fn no_line_closes_or_shows_an_app_that_is_kept_out() {
    let config = Config::from_toml("[apps]\nhidden = ['Mail']").unwrap();
    let lines = |mode, lines: &[&str]| {
        let mut platform = keep(Box::new(desktop()), &config.apps);
        let mut calls = vec![("observe", json!({ "window": 101 }))];
        let one = |(at, line): (usize, &&str)| act(at as u64 + 1, line);
        calls.extend(lines.iter().enumerate().map(one));
        calls_on(Ok(platform.as_mut()), mode, &config, &calls)
    };
    let mut out = lines(Mode::Drive, &["close \"mail\""]);
    assert!(out[1].1 && out[1].0.contains("no window"), "{out:?}");
    out.extend(lines(Mode::Guide, &["circle button \"Send\" \"here\""]));
    assert!(out[3].1, "{out:?}");
    for (text, _) in &out {
        let of_mail = text.contains("Inbox (2)") || text.contains("Ana");
        assert!(!of_mail, "{text}");
    }
}

/// The settings of the agent that works a window may differ from these.
#[test]
fn the_list_of_agents_does_not_name_an_app_that_is_kept_out() {
    let scratch = Scratch::new("kept");
    let one = scratch.agent("run", Mode::Background, Desktop::Person);
    let windows = [window(1, "bank", "Accounts"), window(2, "mail", "Letters")];
    one.windows(&windows.each_ref());
    let text = fs::read_to_string(scratch.file()).unwrap();
    let text = format!("{text}\n[apps]\nhidden = ['Bank']\n");
    fs::write(scratch.file(), text).unwrap();
    let (text, data) = scratch.show();
    let shown = format!("{text}{data}");
    assert!(shown.contains("kept out by [apps]"), "{shown}");
    assert!(shown.contains("Letters"), "{shown}");
    let of_bank = shown.contains("Accounts") || shown.contains("bank");
    assert!(!of_bank, "{shown}");
}
