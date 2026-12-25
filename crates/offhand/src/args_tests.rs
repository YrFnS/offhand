use std::path::PathBuf;

use offhand_core::error::{Error, ErrorCode};
use offhand_core::modes::Mode;
use offhand_core::perception::{Filter, Role};
use offhand_core::platform::WindowHandle;

use crate::args::{ActArgs, Cli, DoctorArgs, McpArgs, ObserveArgs, Pick, WindowsArgs, parse};

fn cli(args: &[&str]) -> Result<Cli, Error> {
    parse(args.iter().map(|arg| (*arg).to_owned()))
}

#[test]
fn no_arguments_shows_help() {
    assert_eq!(cli(&[]).unwrap(), Cli::Help);
    assert_eq!(cli(&["--help"]).unwrap(), Cli::Help);
    assert_eq!(cli(&["--version"]).unwrap(), Cli::Version);
    assert_eq!(cli(&["act", "wait 1", "-h"]).unwrap(), Cli::Help);
}

#[test]
fn act_reads_lines_and_options_in_any_order() {
    let parsed = cli(&[
        "act", "click #1", "--json", "--mode", "drive", "wait 5", "--config", "c.toml", "--text",
        "a b",
    ])
    .unwrap();
    assert_eq!(
        parsed,
        Cli::Act(ActArgs {
            lines: vec!["click #1".to_owned(), "wait 5".to_owned()],
            stdin: false,
            mode: Some(Mode::Drive),
            pick: Pick::Keyboard,
            snapshot: None,
            text: Some("a b".to_owned()),
            config: Some(PathBuf::from("c.toml")),
            json: true,
        })
    );
}

#[test]
fn act_reads_the_window_and_the_mark_a_real_mode_needs() {
    let act = |options: &[&str]| match cli(&[&["act", "wait 1"], options].concat()) {
        Ok(Cli::Act(parsed)) => Ok((parsed.pick, parsed.snapshot)),
        Ok(_) => panic!("expected act"),
        Err(error) => Err(error.code),
    };
    let mark = Some("0a1b".to_owned());
    assert_eq!(
        act(&["--window", "7", "--snapshot", "0a1b"]),
        Ok((Pick::Handle(WindowHandle(7)), mark.clone()))
    );
    assert_eq!(
        act(&["--snapshot", "0a1b", "--app", "Mail"]),
        Ok((Pick::App("Mail".to_owned()), mark))
    );
    assert_eq!(
        act(&["--title", "Inbox"]),
        Ok((Pick::Title("Inbox".to_owned()), None))
    );
    for bad in [
        &["--window", "seven"][..],
        &["--window", "7", "--app", "Mail"][..],
        &["--snapshot"][..],
    ] {
        assert_eq!(act(bad), Err(ErrorCode::InvalidArgs), "{bad:?}");
    }
}

#[test]
fn double_dash_ends_the_options() {
    let Cli::Act(parsed) = cli(&["act", "--", "--json"]).unwrap() else {
        panic!("expected act");
    };
    assert_eq!(parsed.lines, ["--json"]);
    assert!(!parsed.json);
}

#[test]
fn act_wants_lines_or_stdin_but_not_both() {
    assert!(cli(&["act", "--stdin"]).is_ok());
    for bad in [&["act"][..], &["act", "--stdin", "wait 5"][..]] {
        assert_eq!(cli(bad).unwrap_err().code, ErrorCode::InvalidArgs);
    }
}

#[test]
fn rejects_what_it_does_not_know() {
    for bad in [
        &["fly"][..],
        &["act", "--fast", "wait 5"][..],
        &["act", "--mode"][..],
        &["act", "--mode", "turbo", "wait 5"][..],
    ] {
        assert_eq!(cli(bad).unwrap_err().code, ErrorCode::InvalidArgs);
    }
}

#[test]
fn windows_reads_its_two_options() {
    assert_eq!(
        cli(&["windows"]).unwrap(),
        Cli::Windows(WindowsArgs::default())
    );
    assert_eq!(
        cli(&["windows", "--config", "c.toml", "--json"]).unwrap(),
        Cli::Windows(WindowsArgs {
            config: Some(PathBuf::from("c.toml")),
            json: true,
        })
    );
    assert_eq!(cli(&["windows", "-h"]).unwrap(), Cli::Help);
}

#[test]
fn doctor_reads_its_two_options_and_nothing_else() {
    assert_eq!(
        cli(&["doctor"]).unwrap(),
        Cli::Doctor(DoctorArgs::default())
    );
    assert_eq!(
        cli(&["doctor", "--json", "--config", "c.toml"]).unwrap(),
        Cli::Doctor(DoctorArgs {
            config: Some(PathBuf::from("c.toml")),
            json: true,
        })
    );
    assert_eq!(cli(&["doctor", "--help"]).unwrap(), Cli::Help);
    for bad in [
        &["doctor", "--fix"][..],
        &["doctor", "extra"][..],
        &["doctor", "--config"][..],
    ] {
        assert_eq!(
            cli(bad).unwrap_err().code,
            ErrorCode::InvalidArgs,
            "{bad:?}"
        );
    }
}

#[test]
fn observe_reads_every_option() {
    let parsed = cli(&[
        "observe",
        "--app",
        "mail",
        "--interactive",
        "--within",
        "#7",
        "--text",
        "sam",
        "--role",
        "field",
        "--json",
        "--config",
        "c.toml",
    ])
    .unwrap();
    assert_eq!(
        parsed,
        Cli::Observe(ObserveArgs {
            pick: Pick::App("mail".to_owned()),
            filter: Filter {
                interactive: true,
                surfaces: false,
                subtree: Some(7),
                text: Some("sam".to_owned()),
                role: Some(Role::TextField),
                from: None,
            },
            screenshot: None,
            numbers: false,
            config: Some(PathBuf::from("c.toml")),
            json: true,
        })
    );
    assert_eq!(cli(&["observe", "--help"]).unwrap(), Cli::Help);
}

fn observe(options: &[&str]) -> Result<ObserveArgs, Error> {
    let Cli::Observe(parsed) = cli(&[&["observe"], options].concat())? else {
        panic!("expected observe");
    };
    Ok(parsed)
}

#[test]
fn observe_chooses_one_window_at_most() {
    let pick = |options: &[&str]| observe(options).unwrap().pick;
    assert_eq!(pick(&[]), Pick::Keyboard);
    assert_eq!(pick(&["--window", "42"]), Pick::Handle(WindowHandle(42)));
    assert_eq!(pick(&["--app", "mail"]), Pick::App("mail".to_owned()));
    assert_eq!(pick(&["--title", "Inbox"]), Pick::Title("Inbox".to_owned()));

    for two in [
        &["--window", "42", "--app", "mail"][..],
        &["--app", "mail", "--title", "Inbox"][..],
        &["--title", "Inbox", "--window", "42"][..],
        &["--app", "mail", "--app", "mail"][..],
    ] {
        let error = observe(two).unwrap_err();
        assert_eq!(error.code, ErrorCode::InvalidArgs, "{two:?}");
        assert!(error.message.contains("at most one"), "{two:?}");
    }
}

#[test]
fn within_takes_an_id_with_or_without_its_mark() {
    for id in ["#7", "7"] {
        assert_eq!(observe(&["--within", id]).unwrap().filter.subtree, Some(7));
    }
}

#[test]
fn an_unknown_role_lists_the_roles() {
    let error = observe(&["--role", "wizard"]).unwrap_err();
    assert_eq!(error.code, ErrorCode::InvalidArgs);
    assert!(error.message.starts_with("unknown role `wizard`; use "));
    for role in Role::ALL {
        assert!(error.message.contains(role.word()), "{}", role.word());
    }
}

#[test]
fn observe_and_windows_reject_what_they_do_not_know() {
    for bad in [
        &["observe", "--fast"][..],
        &["observe", "extra"][..],
        &["observe", "--window"][..],
        &["observe", "--window", "notepad"][..],
        &["observe", "--window", "-1"][..],
        &["observe", "--app"][..],
        &["observe", "--title"][..],
        &["observe", "--within", "seven"][..],
        &["observe", "--within", "#"][..],
        &["observe", "--from"][..],
        &["observe", "--from", "-1"][..],
        &["observe", "--text"][..],
        &["observe", "--role"][..],
        &["observe", "--role", "Button"][..],
        &["observe", "--config"][..],
        &["windows", "--fast"][..],
        &["windows", "extra"][..],
        &["windows", "--config"][..],
        &["windows", "--interactive"][..],
    ] {
        assert_eq!(
            cli(bad).unwrap_err().code,
            ErrorCode::InvalidArgs,
            "{bad:?}"
        );
    }
}

#[test]
fn mcp_reads_its_mode_and_config_and_nothing_else() {
    assert_eq!(cli(&["mcp"]).unwrap(), Cli::Mcp(McpArgs::default()));
    let parsed = cli(&["mcp", "--config", "c.toml", "--mode", "background"]).unwrap();
    assert_eq!(
        parsed,
        Cli::Mcp(McpArgs {
            mode: Some(Mode::Background),
            config: Some(PathBuf::from("c.toml")),
            print_config: false,
            read_only: false,
            http: None,
        })
    );
    let parsed = cli(&["mcp", "--print-config", "--mode", "drive"]).unwrap();
    assert_eq!(
        parsed,
        Cli::Mcp(McpArgs {
            mode: Some(Mode::Drive),
            config: None,
            print_config: true,
            read_only: false,
            http: None,
        })
    );
    assert_eq!(cli(&["mcp", "-h"]).unwrap(), Cli::Help);
    for bad in [
        &["mcp", "--json"][..],
        &["mcp", "--mode"][..],
        &["mcp", "--mode", "fast"][..],
        &["mcp", "--config"][..],
        &["mcp", "--print-config", "--mode", "fast"][..],
        &["mcp", "--print-config", "--config"][..],
        &["mcp", "click #1"][..],
    ] {
        assert_eq!(
            cli(bad).unwrap_err().code,
            ErrorCode::InvalidArgs,
            "{bad:?}"
        );
    }
}

#[test]
fn apps_and_displays_read_their_two_options() {
    use crate::args::ListArgs;

    let both = || ListArgs {
        config: Some(PathBuf::from("c.toml")),
        json: true,
    };
    let options = ["--json", "--config", "c.toml"];
    assert_eq!(cli(&["apps"]).unwrap(), Cli::Apps(ListArgs::default()));
    assert_eq!(
        cli(&[&["apps"][..], &options].concat()).unwrap(),
        Cli::Apps(both())
    );
    assert_eq!(
        cli(&["displays"]).unwrap(),
        Cli::Displays(ListArgs::default())
    );
    assert_eq!(
        cli(&[&["displays"][..], &options].concat()).unwrap(),
        Cli::Displays(both())
    );
    assert_eq!(
        cli(&[&["models"][..], &options].concat()).unwrap(),
        Cli::Models(both())
    );
    for command in ["apps", "displays", "models"] {
        assert_eq!(cli(&[command, "--help"]).unwrap(), Cli::Help);
        for bad in [&["--fast"][..], &["extra"], &["--config"], &["--app", "x"]] {
            let error = cli(&[&[command][..], bad].concat()).unwrap_err();
            assert_eq!(error.code, ErrorCode::InvalidArgs, "{command} {bad:?}");
        }
    }
}

#[test]
fn act_and_mcp_take_no_watch_with_or_without_a_desktop_and_no_other_command_does() {
    use offhand_core::desktop::Desktop;

    let lines = || ActArgs {
        lines: vec!["wait 1".to_owned()],
        ..ActArgs::default()
    };
    let own = cli(&["act", "--no-watch", "--desktop", "own", "wait 1"]);
    assert_eq!(own, Ok(Cli::ActNoWatch(Some(Desktop::Own), lines())));
    // With no desktop named, the setting may still choose the agent's own.
    let none = cli(&["act", "wait 1", "--no-watch"]);
    assert_eq!(none, Ok(Cli::ActNoWatch(None, lines())));
    let server = cli(&["mcp", "--desktop", "own", "--no-watch"]);
    let expected = Cli::McpNoWatch(Some(Desktop::Own), McpArgs::default());
    assert_eq!(server, Ok(expected));
    let server = cli(&["mcp", "--no-watch"]);
    assert_eq!(server, Ok(Cli::McpNoWatch(None, McpArgs::default())));
    // It takes no value, and a line after `--` is a line.
    let line = cli(&["act", "--", "--no-watch"]).unwrap();
    assert!(matches!(line, Cli::Act(args) if args.lines == ["--no-watch"]));
    for command in ["observe", "windows", "screenshot", "apps", "doctor"] {
        let error = cli(&[command, "--no-watch"]).unwrap_err();
        assert_eq!(error.code, ErrorCode::InvalidArgs, "{command}");
    }
    // What reaches the run: the desktop named and whether it is watched.
    for begins in [["act", "wait 1"].as_slice(), ["mcp"].as_slice()] {
        let place = |options: &[&str]| cli(&[begins, options].concat()).unwrap().place();
        let own = Some(Desktop::Own);
        assert_eq!(place(&["--no-watch", "--desktop", "own"]), (own, true));
        assert_eq!(place(&["--no-watch"]), (None, true), "{begins:?}");
        assert_eq!(place(&["--desktop", "own"]), (own, false), "{begins:?}");
        assert_eq!(place(&[]), (None, false), "{begins:?}");
    }
    assert_eq!(cli(&["windows"]).unwrap().place(), (None, false));
    // The help names it for both, and says what the watch window is.
    let help = crate::HELP.split_whitespace().collect::<Vec<_>>().join(" ");
    assert_eq!(help.matches("--no-watch Do not show").count(), 2, "{help}");
    assert!(help.contains("is never the active one, lets every click through"));
    assert!(help.contains("--mode, --desktop, --no-watch, --config or --read-only"));
}

/// Under each "Options for" heading, every option's text and every line
/// that goes on with it start in one column.
#[test]
fn the_help_text_of_every_option_starts_in_one_column() {
    const COLUMN: usize = 37;
    let mut options = false;
    for line in crate::HELP.lines() {
        if line.is_empty() || !line.starts_with(' ') {
            options = line.starts_with("Options for");
            continue;
        }
        if !options {
            continue;
        }
        let (head, text) = line.split_at(COLUMN.min(line.len()));
        let lead = head.trim_end();
        assert!(head.ends_with(' ') && !text.starts_with(' '), "{line:?}");
        assert!(lead.is_empty() || lead.starts_with("  --"), "{line:?}");
    }
}
