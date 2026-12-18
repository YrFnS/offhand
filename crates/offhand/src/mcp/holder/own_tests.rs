//! The server's session on the agent's own desktop, against a scripted
//! desktop that stands for it: the mail window is the app `act` opens.

use std::time::{Duration, Instant};

use offhand_core::config::Config;
use offhand_core::desktop::Desktop;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::modes::Mode;
use offhand_core::perception::Filter;
use offhand_core::platform::OpenTarget;
use offhand_core::platform::fake::FakePlatform;

use super::Holder;
use crate::args::{Cli, McpArgs, Pick, parse};
use crate::mcp::print_config::render_on;
use crate::test_desktop::desktop;

const NOTE: &str = " on the agent's own desktop, which starts empty: `open` an app with act, \
                    snapshot 0, then observe its window by `app` or `title`";

/// The scripted desktop, with an app to open.
fn machine() -> FakePlatform {
    let mut platform = desktop();
    platform.set_installed(&["Mail"]);
    platform
}

/// A background server's holder on the agent's own desktop.
fn holder(config: &Config) -> Holder {
    let holder = Holder::new(Mode::Background, config).unwrap();
    holder.on_desktop(Desktop::Own).unwrap()
}

fn mail() -> Pick {
    Pick::App("mail".to_owned())
}

#[test]
fn act_opens_the_app_before_any_window_is_bound_and_observe_binds_it() {
    let mut platform = machine();
    let mut holder = holder(&Config::default());
    assert_eq!(holder.desktop(), Desktop::Own);
    let empty = format!("mode background{NOTE}\nwindow none\nsnapshot none\nrunning");
    assert_eq!(holder.status(), empty);

    let opened = holder
        .act(&mut platform, 0, "open \"Mail\"\nwait 1")
        .unwrap();
    assert_eq!((opened.done, opened.stopped), (2, None));
    assert_eq!(platform.opened(), [OpenTarget::App("Mail".to_owned())]);
    assert_eq!(holder.status(), empty, "opening binds no window");

    let (number, ..) = holder
        .observe(&mut platform, &mail(), &Filter::default())
        .unwrap();
    assert_eq!(number, 1);
    let ran = holder.act(&mut platform, number, "click #7").unwrap();
    assert_eq!((ran.done, ran.stopped), (1, None));
    // And what it cannot do there names the desktop.
    let stop = holder
        .act(&mut platform, number, "move #7")
        .unwrap()
        .stopped
        .unwrap();
    assert_eq!(stop.error.code, ErrorCode::NeedsDrive);
    assert!(stop.error.message.contains("the agent's own desktop"));
}

#[test]
fn before_a_window_is_bound_a_line_that_needs_one_is_stale() {
    let mut platform = machine();
    let mut holder = holder(&Config::default());
    // An element is of a snapshot, and there is none.
    let named = holder.act(&mut platform, 0, "click #7").unwrap_err();
    assert_eq!(named.code, ErrorCode::StaleRef);
    let keys = holder.act(&mut platform, 0, "key tab").unwrap();
    let stop = keys.stopped.expect("`key` needs a window");
    assert_eq!(stop.error.code, ErrorCode::StaleRef);
    assert!(stop.error.message.contains("no window yet"), "{stop:?}");
    let other = holder.act(&mut platform, 3, "wait 1").unwrap_err();
    assert_eq!(other.code, ErrorCode::StaleRef, "the snapshot is 0");
    assert!(platform.received().is_empty() && platform.opened().is_empty());
}

#[test]
fn on_the_persons_desktop_act_before_observe_is_as_it_was() {
    for desktop in [None, Some(Desktop::Person)] {
        let mut platform = machine();
        let mut holder = Holder::new(Mode::Background, &Config::default()).unwrap();
        if let Some(desktop) = desktop {
            holder = holder.on_desktop(desktop).unwrap();
        }
        let refused = holder.act(&mut platform, 0, "open \"Mail\"").unwrap_err();
        let said = "no snapshot is current; observe first";
        assert_eq!(refused, Error::new(ErrorCode::StaleRef, said));
        assert!(platform.opened().is_empty());
        let status = "mode background\nwindow none\nsnapshot none\nrunning";
        assert_eq!(holder.status(), status);
    }
}

#[test]
fn the_session_that_opened_is_the_one_that_is_bound() {
    // Two lines for the whole session: the `open` is the first of them.
    let mut config = Config::default();
    config.limits.session_lines = 2;
    let mut platform = machine();
    let mut holder = holder(&config);
    holder.act(&mut platform, 0, "open \"Mail\"").unwrap();
    // A first read that fails binds nothing, and loses no count.
    let all = Filter::default();
    platform.fail_after(2, Error::new(ErrorCode::PermissionMissing, "no access"));
    let failed = holder.observe(&mut platform, &mail(), &all).unwrap_err();
    assert_eq!(failed.code, ErrorCode::PermissionMissing);
    assert!(holder.status().contains("window none"));

    let (number, ..) = holder.observe(&mut platform, &mail(), &all).unwrap();
    let second = holder.act(&mut platform, number, "wait 1\nwait 1").unwrap();
    assert_eq!(second.done, 1);
    let stop = second.stopped.expect("the third line is one too many");
    assert_eq!(stop.error.code, ErrorCode::Refused);
    assert!(stop.error.message.contains("session_lines"), "{stop:?}");
}

#[test]
fn the_persons_stop_ends_a_session_that_has_no_window_yet() {
    let mut platform = machine();
    let mut holder = holder(&Config::default());
    // The watch begins with the first line; the person presses after it.
    holder.act(&mut platform, 0, "wait 1").unwrap();
    let now = Instant::now();
    platform.press(&[now, now + Duration::from_millis(300)]);
    let seen = holder.act(&mut platform, 0, "open \"Mail\"").unwrap();
    let stop = seen.stopped.expect("the person stopped the session");
    assert_eq!(stop.error.code, ErrorCode::Refused);
    assert!(platform.opened().is_empty());
    assert_eq!(holder.running().unwrap_err().code, ErrorCode::Refused);
    assert!(
        holder
            .status()
            .ends_with("only restarting the server continues")
    );
}

#[test]
fn the_desktop_goes_with_background_mode_only() {
    let made = |mode| Holder::new(mode, &Config::default()).unwrap();
    let refused = made(Mode::Drive).on_desktop(Desktop::Own).err();
    assert_eq!(
        refused.map(|error| error.code),
        Some(ErrorCode::InvalidArgs)
    );
    // A dry run changes nothing, and neither does a read-only server.
    let dry = made(Mode::DryRun).on_desktop(Desktop::Own).unwrap();
    assert_eq!(dry.desktop(), Desktop::Person);
    let read_only = made(Mode::Background).read_only();
    let read_only = read_only.on_desktop(Desktop::Own).unwrap();
    assert_eq!(read_only.desktop(), Desktop::Person);
    assert!(!read_only.status().contains("own desktop"));
}

#[test]
fn mcp_takes_the_desktop_as_an_option_and_prints_it_into_the_entry() {
    let cli = |args: &[&str]| parse(args.iter().map(|arg| (*arg).to_owned()));
    let background = McpArgs {
        mode: Some(Mode::Background),
        ..McpArgs::default()
    };
    let parsed = cli(&["mcp", "--mode", "background", "--desktop", "own"]);
    assert_eq!(parsed, Ok(Cli::McpOn(Desktop::Own, background)));
    let person = cli(&["mcp", "--desktop", "person"]);
    assert_eq!(person, Ok(Cli::McpOn(Desktop::Person, McpArgs::default())));
    for bad in [&["mcp", "--desktop"][..], &["mcp", "--desktop", "mine"]] {
        assert_eq!(cli(bad).unwrap_err().code, ErrorCode::InvalidArgs);
    }

    let run = (Some(Mode::Background), Some(Desktop::Own));
    let shown = render_on("offhand", false, run, None);
    let args = r#""args": [
        "mcp",
        "--mode",
        "background",
        "--desktop",
        "own"
      ]"#;
    assert!(shown.contains(args), "{shown}");
    assert!(shown.contains(r#"args = ["mcp", "--mode", "background", "--desktop", "own"]"#));
    // A call that names none prints none, as before.
    let plain = render_on("offhand", false, (Some(Mode::Background), None), None);
    assert!(!plain.contains("--desktop"));
}
