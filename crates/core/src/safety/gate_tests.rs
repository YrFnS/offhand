use super::{Decision, RiskRules, check};
use crate::actions::parse_line;
use crate::config::Config;
use crate::perception::{Capabilities, Element, Role, State};

fn rules() -> RiskRules {
    Config::default().risk_rules().unwrap()
}

fn element(name: &str, password: bool) -> Element {
    Element {
        id: 1,
        depth: 0,
        role: Role::Button,
        name: name.to_owned(),
        value: None,
        state: State {
            password,
            ..State::default()
        },
        bounds: None,
        capabilities: Capabilities::default(),
    }
}

fn decide(line: &str, element: Option<&Element>) -> Decision {
    check(&parse_line(line).unwrap(), element, None, &rules())
}

/// What the gate says of a drag from `element` to `end`.
fn drop_on(line: &str, element: Option<&Element>, end: Option<&Element>) -> Decision {
    check(&parse_line(line).unwrap(), element, end, &rules())
}

fn confirms(line: &str, element: Option<&Element>) -> bool {
    matches!(decide(line, element), Decision::Confirm(_))
}

#[test]
fn harmless_commands_pass() {
    let save = element("Save draft", false);
    for line in [
        "click #1",
        "move #1",
        "scroll down 3",
        "wait 100",
        "focus #1",
        r#"type "hello""#,
        "key ctrl+c",
        "key enter",
    ] {
        assert_eq!(decide(line, Some(&save)), Decision::Allow, "{line}");
    }
}

#[test]
fn a_risky_label_needs_approval() {
    for name in ["Send", "Delete account", "PAY NOW", "Sign out", "Send…"] {
        assert!(confirms("click #1", Some(&element(name, false))), "{name}");
    }
}

#[test]
fn a_drag_is_judged_on_the_element_it_starts_on() {
    // A drag that ends where it starts is a press and a release there: a
    // click by another name.
    let send = element("Send", false);
    assert!(confirms("drag #1 #1", Some(&send)));
    assert!(confirms("drag #1 #2", Some(&send)));
    let save = element("Save draft", false);
    assert_eq!(decide("drag #1 #2", Some(&save)), Decision::Allow);
}

#[test]
fn a_drag_is_judged_on_the_element_it_ends_on_too() {
    // What is dragged is let go there, as onto a bin.
    let (save, delete) = (element("Save draft", false), element("Delete", false));
    let send = element("Send", false);
    assert_eq!(
        drop_on("drag #1 #2", Some(&save), Some(&save)),
        Decision::Allow
    );
    // A reason to ask says what is at each end, whichever needs the yes.
    let (harmless, risky) = (
        "\"Save draft\" matches no risk word",
        "\"Delete\" matches the risk word `delete`",
    );
    for (start, end, reason) in [
        (
            &save,
            &delete,
            format!("{harmless}; where the drag ends, {risky}"),
        ),
        (
            &delete,
            &save,
            format!("{risky}; where the drag ends, {harmless}"),
        ),
        (
            &send,
            &delete,
            format!("\"Send\" matches the risk word `send`; where the drag ends, {risky}"),
        ),
    ] {
        assert_eq!(
            drop_on("drag #1 #2", Some(start), Some(end)),
            Decision::Confirm(reason)
        );
    }
}

#[test]
fn a_press_on_a_point_is_judged_on_the_element_there() {
    let (save, close) = (element("Save draft", false), element("Close", false));
    for line in [
        "click 640,400",
        "click 640,400 right",
        "click 640,400 double",
    ] {
        assert_eq!(decide(line, Some(&save)), Decision::Allow, "{line}");
        assert_eq!(
            decide(line, Some(&close)),
            Decision::Confirm("\"Close\" matches the risk word `close`".to_owned()),
            "{line}"
        );
    }
    assert_eq!(
        drop_on("drag 1,2 3,4", Some(&save), Some(&save)),
        Decision::Allow
    );
    assert!(confirms("drag 1,2 #1", Some(&close)));
    assert_eq!(
        drop_on("drag #1 3,4", Some(&save), Some(&close)),
        Decision::Confirm(
            "\"Save draft\" matches no risk word; where the drag ends, \"Close\" matches the \
             risk word `close`"
                .to_owned()
        )
    );
}

#[test]
fn a_press_on_a_point_needs_approval_when_nothing_says_what_is_there() {
    let unknown = |point: &str| {
        format!("nothing says what is at the point {point}, so a press there cannot be judged")
    };
    assert_eq!(
        decide("click 640,400", None),
        Decision::Confirm(unknown("640,400"))
    );
    assert_eq!(
        decide("drag 1,2 #1", None),
        Decision::Confirm(unknown("1,2"))
    );
    let save = element("Save draft", false);
    assert_eq!(
        drop_on("drag #1 3,4", Some(&save), None),
        Decision::Confirm(format!(
            "\"Save draft\" matches no risk word; where the drag ends, {}",
            unknown("3,4")
        ))
    );
    // Nothing is known of either end.
    assert_eq!(
        decide("drag 1,2 3,4", None),
        Decision::Confirm(format!(
            "{}; where the drag ends, {}",
            unknown("1,2"),
            unknown("3,4")
        ))
    );
    // A numbered element that was not read is one of a dry run on the
    // command line, which reads no screen and says so.
    for line in ["click #1", "drag #1 #2"] {
        assert_eq!(decide(line, None), Decision::Allow, "{line}");
    }
    // Neither a move nor the wheel presses anything.
    for line in ["move 640,400", "scroll 640,400 down"] {
        assert_eq!(decide(line, None), Decision::Allow, "{line}");
    }
}

#[test]
fn risk_words_match_whole_words_only() {
    for name in [
        "Sender name",
        "Resend later",
        "Payment history",
        "Undeleted",
    ] {
        assert_eq!(
            decide("click #1", Some(&element(name, false))),
            Decision::Allow,
            "{name}"
        );
    }
}

#[test]
fn enter_or_space_on_a_risky_button_needs_approval() {
    let send = element("Send", false);
    assert!(confirms("key enter", Some(&send)));
    assert!(confirms("key space", Some(&send)));
    assert_eq!(decide("key tab", Some(&send)), Decision::Allow);
}

#[test]
fn risk_shortcuts_need_approval_anywhere_in_the_line() {
    assert!(confirms("key alt+f4", None));
    assert!(confirms("key ctrl+a ctrl+w", None));
}

#[test]
fn typing_into_a_password_field_needs_approval() {
    let field = element("Password", true);
    assert!(confirms(r#"type "hunter2""#, Some(&field)));
    assert!(confirms(r#"set #1 "hunter2""#, Some(&field)));
}

#[test]
fn open_allows_web_addresses_and_app_names_only() {
    assert_eq!(decide(r#"open "Notepad""#, None), Decision::Allow);
    assert_eq!(
        decide(r#"open "HTTPS://example.com/a""#, None),
        Decision::Allow
    );
    for what in [
        r"C:\tools\run.exe",
        "/usr/bin/env",
        "file:///etc/passwd",
        "mailto:a@b.c",
    ] {
        assert!(confirms(&format!("open {what:?}"), None), "{what}");
    }
}

#[test]
fn typed_space_or_new_line_presses_a_risky_control() {
    let send = element("Send", false);
    for line in [
        r#"type "\n""#,
        r#"type " ""#,
        r#"type "hi\r""#,
        r#"type "a b""#,
    ] {
        assert!(confirms(line, Some(&send)), "{line}");
    }
    assert_eq!(decide(r#"type "hi""#, Some(&send)), Decision::Allow);
    let draft = element("Save draft", false);
    assert_eq!(decide(r#"type "a b\n""#, Some(&draft)), Decision::Allow);
}

#[test]
fn a_reason_never_carries_control_characters() {
    let button = element("Send\r\u{1b}[2J", false);
    for (line, element) in [
        ("click #1", Some(&button)),
        (r#"confirm "ok\r\u{1b}[2J""#, None),
        (r#"open "C:\\x\r\u{202e}.exe""#, None),
    ] {
        let Decision::Confirm(reason) = decide(line, element) else {
            panic!("`{line}` should need approval");
        };
        assert!(!reason.contains(crate::text::is_unprintable), "{reason:?}");
    }
}

#[test]
fn open_schemes_come_from_the_config() {
    let rules = RiskRules::new(&[], &[], &["mailto:".to_owned(), "HTTPS://".to_owned()]).unwrap();
    let decide = |what: &str| {
        check(
            &parse_line(&format!("open {what:?}")).unwrap(),
            None,
            None,
            &rules,
        )
    };
    assert_eq!(decide("mailto:a@b.c"), Decision::Allow);
    assert_eq!(decide("https://example.com"), Decision::Allow);
    assert!(matches!(decide("http://example.com"), Decision::Confirm(_)));
    assert!(matches!(decide("https:"), Decision::Confirm(_)));
}

#[test]
fn every_default_risk_shortcut_needs_approval() {
    for combo in [
        "alt+f4",
        "ctrl+f4",
        "ctrl+q",
        "ctrl+shift+q",
        "ctrl+w",
        "ctrl+shift+w",
        "meta+q",
        "meta+shift+q",
        "meta+w",
        "meta+shift+w",
        "shift+delete",
        "ctrl+enter",
        "meta+enter",
    ] {
        assert!(confirms(&format!("key {combo}"), None), "{combo}");
    }
}

#[test]
fn open_treats_file_like_names_as_files() {
    for what in [
        "payload.bat",
        "notes.txt",
        "..",
        ".",
        "~",
        "%USERPROFILE%",
        "$HOME",
        "",
    ] {
        assert!(confirms(&format!("open {what:?}"), None), "{what:?}");
    }
    for app in ["Notepad++", "Visual Studio Code", "Paint 3D", "متصفح"] {
        assert_eq!(
            decide(&format!("open {app:?}"), None),
            Decision::Allow,
            "{app}"
        );
    }
}

#[test]
fn invisible_characters_do_not_hide_a_risk_word() {
    for name in [
        "S\u{ad}end",
        "Sen\u{200b}d",
        "De\u{200d}lete",
        "\u{feff}Pay",
    ] {
        assert!(
            confirms("click #1", Some(&element(name, false))),
            "{name:?}"
        );
    }
}

#[test]
fn more_ways_to_leave_or_spend_are_risky() {
    for name in [
        "Logout",
        "Sign off",
        "Place order",
        "Checkout",
        "Transfer",
        "Uninstall",
        "Unsubscribe",
        "Empty Recycle Bin",
        "Discard changes",
    ] {
        assert!(confirms("click #1", Some(&element(name, false))), "{name}");
    }
}

#[test]
fn a_written_confirm_always_asks() {
    assert_eq!(
        decide(r#"confirm "Send it?""#, None),
        Decision::Confirm("Send it?".to_owned())
    );
}

#[test]
fn risk_words_work_in_other_scripts() {
    let rules = RiskRules::new(&["حذف".to_owned()], &[], &[]).unwrap();
    let delete = element("حذف الملف", false);
    let command = parse_line("click #1").unwrap();
    assert!(matches!(
        check(&command, Some(&delete), None, &rules),
        Decision::Confirm(_)
    ));
}

#[test]
fn a_bad_risk_key_is_a_config_error() {
    let error = RiskRules::new(&[], &["ctrl+nope".to_owned()], &[]).unwrap_err();
    assert_eq!(error.code, crate::error::ErrorCode::InvalidConfig);
}

#[test]
fn a_list_set_opens_and_the_option_it_chooses_are_judged_as_clicks_are() {
    let set = |value: &str, on: &Element| decide(&format!("set #1 \"{value}\""), Some(on));
    // A search box is a combo box as well, and takes any text.
    let mut list = element("What to do", false);
    (list.role, list.capabilities.set_value) = (Role::ComboBox, true);
    assert_eq!(set("Delete all", &list), Decision::Allow);
    list.capabilities.chosen = true;
    let risky = "\"Delete all\" matches the risk word `delete`".to_owned();
    assert_eq!(set("Delete all", &list), Decision::Confirm(risky));
    assert_eq!(set("Keep all", &list), Decision::Allow);
    list.name = "Delete".to_owned();
    assert!(matches!(set("Keep all", &list), Decision::Confirm(_)));
}
