//! The server's session on the agent's own desktop, against a scripted
//! desktop that stands for it: the mail window is the app `act` opens.

use std::time::{Duration, Instant};

use offhand_core::config::Config;
use offhand_core::desktop::Desktop;
use offhand_core::error::{Error, ErrorCode};
use offhand_core::modes::Mode;
use offhand_core::perception::Filter;
use offhand_core::platform::fake::FakePlatform;
use offhand_core::platform::{OpenTarget, WindowHandle};

use super::Holder;
use crate::args::{Cli, McpArgs, Pick, parse};
use crate::mcp::print_config::render_on;
use crate::test_desktop::desktop;

pub(super) const OWN: &str = "mode background on the agent's own desktop";
/// What the mode line adds while no window is bound.
pub(super) const BEGIN: &str = ", which starts empty: `open` an app with act, snapshot 0, then observe its \
                     window by `app` or `title`";

/// The scripted desktop, with an app to open.
pub(super) fn machine() -> FakePlatform {
    let mut platform = desktop();
    platform.set_installed(&["Mail"]);
    platform
}

/// A background server's holder on the agent's own desktop.
pub(super) fn holder(config: &Config) -> Holder {
    let holder = Holder::new(Mode::Background, config).unwrap();
    holder
        .on_desktop(Some(Desktop::Own), Desktop::Person)
        .unwrap()
}

fn mail() -> Pick {
    Pick::App("mail".to_owned())
}

#[test]
fn act_opens_the_app_before_any_window_is_bound_and_observe_binds_it() {
    let mut platform = machine();
    let mut holder = holder(&Config::default());
    assert_eq!(holder.desktop(), Desktop::Own);
    let empty = format!("{OWN}{BEGIN}\nwindow none\nsnapshot none\nrunning");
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
    // With its window the session is past snapshot 0, and says so no more.
    let status = holder.status();
    assert!(
        status.starts_with(&format!("{OWN}\nwindow 103 ")),
        "{status}"
    );
    assert!(status.ends_with("\nsnapshot 1\nrunning"), "{status}");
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
        if desktop.is_some() {
            holder = holder.on_desktop(desktop, Desktop::Person).unwrap();
        }
        let refused = holder.act(&mut platform, 0, "open \"Mail\"").unwrap_err();
        let said = "no snapshot is current; observe first";
        assert_eq!(refused, Error::new(ErrorCode::StaleRef, said));
        assert!(platform.opened().is_empty());
        let status = "mode background on the person's desktop\nwindow none\nsnapshot none\nrunning";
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
    let (person, own) = (Desktop::Person, Some(Desktop::Own));
    let refused = made(Mode::Drive).on_desktop(own, person).err();
    assert_eq!(
        refused.map(|error| error.code),
        Some(ErrorCode::InvalidArgs)
    );
    // A dry run changes nothing, and neither does a read-only server: each
    // is on the person's desktop, whose windows its `observe` reads, and
    // says that the desktop asked for is not the one it is on.
    let dry = made(Mode::DryRun).on_desktop(own, person).unwrap();
    let read_only = made(Mode::Background).read_only();
    let read_only = read_only.on_desktop(own, person).unwrap();
    for holder in [dry, read_only] {
        assert_eq!(holder.desktop(), person);
        let status = holder.status();
        let (mode, rest) = status.split_once('\n').expect("more than one line");
        assert!(
            mode.starts_with("mode dry-run on the person's desktop"),
            "{mode}"
        );
        let aside = "the agent's own desktop was asked for, and it is for background mode: a dry \
                     run acts on nothing, and what it reads is on the person's desktop\nwindow \
                     none\n";
        assert!(rest.starts_with(aside), "{rest}");
    }
}

/// `default_desktop = "own"` is for background mode. A drive server under
/// it is on the person's desktop, and its `status` says so.
#[test]
fn a_drive_server_under_the_setting_says_that_it_is_on_the_persons_desktop() {
    let holder = Holder::new(Mode::Drive, &Config::default()).unwrap();
    let holder = holder.on_desktop(None, Desktop::Own).unwrap();
    assert_eq!(holder.desktop(), Desktop::Person);
    let said = "mode drive on the person's desktop\nthe agent's own desktop was asked for, and \
                it is for background mode: drive mode runs on the person's desktop\nwindow \
                none\nsnapshot none\nrunning";
    assert_eq!(holder.status(), said);
    // The same setting puts a background server on the agent's own.
    let holder = Holder::new(Mode::Background, &Config::default()).unwrap();
    let holder = holder.on_desktop(None, Desktop::Own).unwrap();
    assert_eq!(holder.desktop(), Desktop::Own);
    assert!(
        holder
            .status()
            .starts_with(&format!("{OWN}{BEGIN}\nwindow none\n"))
    );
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

#[test]
fn status_says_whether_the_person_is_shown_the_agents_own_desktop() {
    use offhand_core::desktop::Shown;

    let mut holder = holder(&Config::default());
    let rest = "window none\nsnapshot none\nrunning";
    // Before the server has made its platform, and on the person's desktop.
    assert_eq!(holder.status(), format!("{OWN}{BEGIN}\n{rest}"));
    let said = [
        (
            Shown::Yes,
            "the person is shown this desktop in a watch window on theirs",
        ),
        (
            Shown::Off,
            "the person is not shown this desktop: the watch window is turned off, by \
             watch.show in the config or by --no-watch",
        ),
        (
            Shown::Failed("Windows could not make the watch window: no".to_owned()),
            "the person is not shown this desktop: Windows could not make the watch window: no",
        ),
    ];
    for (shown, line) in said {
        holder.shown(Some(shown));
        assert_eq!(holder.status(), format!("{OWN}{BEGIN}\n{line}\n{rest}"));
    }
    holder.shown(None);
    assert_eq!(holder.status(), format!("{OWN}{BEGIN}\n{rest}"));
}

#[test]
fn status_asks_the_platform_each_time_whether_the_person_is_shown_the_desktop_now() {
    use offhand_core::desktop::Shown;

    let mut platform = machine();
    let mut holder = holder(&Config::default());
    let rest = "window none\nsnapshot none\nrunning";
    let said = |shown: &Shown| format!("{OWN}{BEGIN}\n{}\n{rest}", shown.said());
    // The watch window was there when the server started.
    holder.shown(Some(Shown::Yes));
    platform.set_shown(true);
    assert_eq!(holder.status_after_look(&mut platform), said(&Shown::Yes));
    // It is lost, and `status` says so, for as long as it is.
    platform.set_shown(false);
    for _ in 0..2 {
        assert_eq!(holder.status_after_look(&mut platform), said(&Shown::Lost));
    }
    // And it is back.
    platform.set_shown(true);
    assert_eq!(holder.status_after_look(&mut platform), said(&Shown::Yes));
    // One that was turned off is not there, whatever a platform answers.
    holder.shown(Some(Shown::Off));
    assert_eq!(holder.status_after_look(&mut platform), said(&Shown::Off));
    // A session that was never shown says nothing of it.
    holder.shown(None);
    let none = format!("{OWN}{BEGIN}\n{rest}");
    assert_eq!(holder.status_after_look(&mut platform), none);
}

/// What `observe` answers on `platform` from a new holder, which is on
/// the agent's own desktop when `own`.
fn missed(platform: &mut FakePlatform, config: &Config, own: bool, pick: &Pick) -> Error {
    let mut holder = if own {
        holder(config)
    } else {
        Holder::new(Mode::Background, config).unwrap()
    };
    let found = holder.observe(platform, pick, &Filter::default());
    found.expect_err("no window is the one asked for")
}

#[test]
fn an_observe_on_the_empty_own_desktop_says_how_to_begin() {
    let begin = "; the agent's own desktop starts empty and has no window yet: call act with \
                 snapshot 0 and the line `open \"App Name\"` first, with a `wait 1000` line \
                 after it when the window is slow to come, then observe its window by `app` or \
                 `title`";
    let name = || "Character Map".to_owned();
    let asked = [
        (
            Pick::App(name()),
            "no window belongs to the app `Character Map`",
        ),
        (
            Pick::Title(name()),
            "no window has `Character Map` in its title",
        ),
        (Pick::Keyboard, "no window has the keyboard"),
    ];
    let (mut platform, config) = (FakePlatform::new(), Config::default());
    for (pick, said) in asked {
        let own = missed(&mut platform, &config, true, &pick);
        let invalid = |message: String| Error::new(ErrorCode::InvalidArgs, message);
        assert_eq!(own, invalid(format!("{said}{begin}")));
        // The person's desktop is not one to open an app on unasked.
        let person = missed(&mut platform, &config, false, &pick);
        assert_eq!(person, invalid(said.to_owned()));
    }
}

#[test]
fn an_observe_that_finds_no_window_on_the_own_desktop_names_the_ones_there() {
    let (mut platform, mut config) = (machine(), Config::default());
    let pick = Pick::App("Mail App".to_owned());
    let said = "no window belongs to the app `Mail App`";
    // Each window as `offhand windows` prints it: a title cannot end its
    // quote or its line.
    let there = "; the windows on the agent's own desktop, each as its handle, its app and its \
                 title: 101 \"notepad\" \"notes.txt - Notepad\", 102 \"Notepad\" \"todo.txt - \
                 Notepad\", 103 \"mail\" \"Inbox (2)\\n#1 button \\\"OK\\\" click\" focused";
    let own = missed(&mut platform, &config, true, &pick);
    assert_eq!(own.code, ErrorCode::InvalidArgs);
    assert_eq!(own.message, format!("{said}{there}"));
    // The titles of the person's windows are not handed out unasked.
    assert_eq!(missed(&mut platform, &config, false, &pick).message, said);
    // A name and a title are cut as a snapshot cuts them.
    config.limits.snapshot_text_chars = 4;
    let cut = missed(&mut platform, &config, true, &Pick::Handle(WindowHandle(9))).message;
    assert!(cut.starts_with("no window has the handle 9; the windows"));
    let windows =
        "101 \"note…\" \"note…\", 102 \"Note…\" \"todo…\", 103 \"mail\" \"Inbo…\" focused";
    assert!(cut.ends_with(&format!(": {windows}")), "{cut}");
}

#[test]
fn print_config_carries_no_watch_into_the_entry() {
    use crate::mcp::print_config::render_all;

    let run = (Some(Mode::Background), Some(Desktop::Own));
    let shown = render_all("offhand", false, run, true, Some("c.toml"));
    let args = r#"["mcp", "--mode", "background", "--desktop", "own", "--no-watch", "--config", "c.toml"]"#;
    assert!(shown.contains(&format!("args = {args}")), "{shown}");
    assert_eq!(shown.matches("\"--no-watch\"").count(), 4, "{shown}");
    assert!(!render_all("offhand", false, run, false, None).contains("--no-watch"));
}
