//! What a snapshot prints is a contract: the text form and the JSON form.
//! Changing a golden file is a breaking change.

mod snapshot_sample;

use offhand_core::actions::{Command, parse_line};
use offhand_core::config::Limits;
use offhand_core::perception::{Capabilities, Filter, Role, Snapshot};
use offhand_core::platform::{ElementHandle, RawElement};
use serde_json::Value;
use snapshot_sample::sample;

#[test]
fn the_text_form_is_the_golden_file() {
    let snapshot = sample();
    let view = snapshot
        .view(&Filter::default(), &Limits::default())
        .expect("no subtree is named");
    let golden = include_str!("golden/snapshot.txt").replace("\r\n", "\n");
    assert_eq!(view.to_text(), golden);
}

#[test]
fn the_json_form_is_the_golden_file() {
    let snapshot = sample();
    let view = snapshot
        .view(&Filter::default(), &Limits::default())
        .expect("no subtree is named");
    let golden: Value = serde_json::from_str(include_str!("golden/snapshot.json"))
        .expect("the golden snapshot is JSON");
    assert_eq!(view.to_json(), golden);
}

#[test]
fn a_disabled_element_lists_no_command() {
    let mut root = RawElement::new(ElementHandle(1), Role::CheckBox, "Remember me");
    // Every capability by name: a new one stops the build here.
    root.capabilities = Capabilities {
        press: true,
        focus: true,
        set_value: true,
        chosen: true,
        option_or_text: true,
        typed: true,
        scroll: true,
        toggle: true,
        expand: true,
        select: true,
    };
    let text = |root: RawElement| {
        let snapshot = Snapshot::from_tree(root);
        let view = snapshot.view(&Filter::default(), &Limits::default());
        view.expect("no subtree is named").to_text()
    };
    let enabled = "#1 checkbox \"Remember me\" click set scroll focus toggle expand select\n";
    assert_eq!(text(root.clone()), enabled);
    root.state.enabled = false;
    assert_eq!(text(root), "#1 checkbox \"Remember me\" disabled\n");
}

/// A caller that searches a list by text is told of the rows whose columns
/// were not read, also when none of them is printed.
#[test]
fn rows_whose_columns_were_not_read_are_told() {
    let window = |unread: bool| {
        let row = |id: u64, name: &str| RawElement::new(ElementHandle(id), Role::ListItem, name);
        let (mut one, mut two) = (row(2, "one"), row(3, "two"));
        one.value = Some("Text".to_owned());
        two.state.columns_unread = unread;
        let mut root = RawElement::new(ElementHandle(1), Role::Window, "Files");
        root.children = vec![one, two];
        Snapshot::from_tree(root)
    };
    let forms = |unread: bool, text: Option<&str>| {
        let filter = Filter {
            text: text.map(str::to_owned),
            ..Filter::default()
        };
        let snapshot = window(unread);
        let view = snapshot.view(&filter, &Limits::default());
        let view = view.expect("no subtree is named");
        (view.to_text(), view.to_json())
    };
    let note = "rows whose columns were not read, as time ran out or the list changed meanwhile, \
                so that no search by text finds what is in them: 1; observe again, scroll, \
                or read one by within and from 0\n";
    let (text, json) = forms(true, None);
    let lines = "#1 window \"Files\"\n #2 listitem \"one\"=\"Text\"\n #3 listitem \"two\"";
    assert_eq!(text, format!("{lines} columns-unread\n{note}"));
    assert_eq!(json["columns_unread"], 1);
    assert_eq!(json["elements"][2]["state"]["columns_unread"], true);
    assert_eq!(json["elements"][1]["state"].get("columns_unread"), None);
    assert_eq!(forms(true, Some("Image")).0, note);

    let (text, json) = forms(false, None);
    assert_eq!(text, format!("{lines}\n"));
    assert_eq!(json.get("columns_unread"), None);
}

/// Where a list says how far down it is, the caller sees that it goes on.
/// Every other element prints as it did, in both forms.
#[test]
fn how_far_down_a_list_is_follows_its_scroll_word_and_nothing_else() {
    let forms = |scrolled, scroll, enabled| {
        let mut list = RawElement::new(ElementHandle(1), Role::List, "Files");
        (list.state.scrolled, list.state.enabled) = (scrolled, enabled);
        list.capabilities.scroll = scroll;
        let snapshot = Snapshot::from_tree(list);
        let view = snapshot.view(&Filter::default(), &Limits::default());
        let view = view.expect("no subtree is named");
        let state = view.to_json()["elements"][0]["state"].clone();
        (view.to_text(), state.get("scrolled").cloned())
    };
    let said = |text: &str, percent: Option<u8>| (format!("{text}\n"), percent.map(Value::from));
    let list = "#1 list \"Files\"";
    let (at_top, at_end) = (forms(Some(0), true, true), forms(Some(100), true, true));
    assert_eq!(at_top, said(&format!("{list} scroll 0%"), Some(0)));
    assert_eq!(at_end, said(&format!("{list} scroll 100%"), Some(100)));
    assert_eq!(
        forms(None, true, true),
        said(&format!("{list} scroll"), None)
    );
    // It accepts no command, so there is no word for the number to follow.
    let disabled = forms(Some(40), true, false);
    assert_eq!(disabled.0, format!("{list} disabled\n"));
}

#[test]
fn a_name_cannot_leave_its_line_or_its_quotes() {
    let hostile = [
        "Save\nclick #1",
        "\" disabled\n#2 button \"Pay",
        "ends in a backslash\\",
        "line\u{2028}separator\u{2029}",
        "tab\there\rreturn\u{1b}[2K",
        "hid\u{200b}den\u{202e}reversed",
    ];
    for name in hostile {
        let snapshot = Snapshot::from_tree(RawElement::new(ElementHandle(9), Role::Button, name));
        let view = snapshot
            .view(&Filter::default(), &Limits::default())
            .expect("no subtree is named");
        let text = view.to_text();
        assert_eq!(text.lines().count(), 1, "{name:?}");
        assert!(text.is_ascii(), "{name:?} left a raw character: {text}");
        // The quoted name is the whole rest of the line, and the command
        // lexer reads it back as the name the screen showed.
        let quoted = text
            .trim_end()
            .strip_prefix("#1 button ")
            .expect("the line starts with the id and the role");
        let read_back = parse_line(&format!("type {quoted}")).expect("one quoted string");
        assert_eq!(
            read_back,
            Command::Type {
                text: name.to_owned()
            }
        );
    }
}

#[test]
fn names_and_values_are_cut_to_the_limit_in_both_forms() {
    let snapshot = sample();
    let short = Limits {
        snapshot_text_chars: 4,
        ..Limits::default()
    };
    let language = Filter {
        subtree: Some(23),
        ..Filter::default()
    };
    let view = snapshot
        .view(&language, &short)
        .expect("the sample has 27 elements");
    assert_eq!(
        view.to_text(),
        "#23 combobox \"Lang…\"=\"Engl…\" collapsed click\n"
    );
    assert_eq!(view.to_json()["elements"][0]["name"], "Lang…");
    assert_eq!(view.to_json()["elements"][0]["value"], "Engl…");
}

#[test]
fn text_with_no_capability_is_cut_to_its_own_limit_in_both_forms() {
    let name = "abcdefghij";
    let mut read = RawElement::new(ElementHandle(2), Role::Text, name);
    read.value = Some(name.to_owned());
    let mut pressed = RawElement::new(ElementHandle(3), Role::Text, name);
    pressed.capabilities.press = true;
    let mut root = RawElement::new(ElementHandle(1), Role::Group, name);
    let title = RawElement::new(ElementHandle(4), Role::Heading, name);
    root.children = vec![read, pressed, title];
    let limits = Limits {
        snapshot_text_chars: 4,
        snapshot_plain_text_chars: 6,
        ..Limits::default()
    };
    let snapshot = Snapshot::from_tree(root);
    let view = snapshot
        .view(&Filter::default(), &limits)
        .expect("no subtree is named");
    // Only the name of the text that accepts no command gets the longer
    // limit: its value, a text that can be pressed and a group do not.
    assert_eq!(
        view.to_text(),
        "#1 group \"abcd…\"\n #2 text \"abcdef…\"=\"abcd…\"\n #3 text \"abcd…\" click\n #4 heading \"abcdef…\"\n"
    );
    let json = view.to_json();
    assert_eq!(json["elements"][0]["name"], "abcd…");
    assert_eq!(json["elements"][1]["name"], "abcdef…");
    assert_eq!(json["elements"][1]["value"], "abcd…");
    assert_eq!(json["elements"][2]["name"], "abcd…");
}

#[test]
fn no_output_holds_a_handle_or_a_password() {
    let snapshot = sample();
    assert_eq!(snapshot.handle(1), Some(ElementHandle(7_000_000)));
    let view = snapshot
        .view(&Filter::default(), &Limits::default())
        .expect("no subtree is named");
    for output in [view.to_text(), view.to_json().to_string()] {
        assert!(!output.contains("7000"), "a handle leaked");
        assert!(!output.contains("hunter2"), "a password leaked");
    }
    // Searching for a password does not find its field either.
    let secret = Filter {
        text: Some("hunter2".to_owned()),
        ..Filter::default()
    };
    let found = snapshot
        .view(&secret, &Limits::default())
        .expect("no subtree is named");
    assert_eq!(found.total(), 0);
    assert_eq!(found.to_text(), "");
}

#[test]
fn every_role_has_one_word_that_reads_back() {
    let mut words = Vec::new();
    for role in Role::ALL {
        let word = role.word();
        assert_eq!(Role::parse(word), Some(role));
        assert!(word.chars().all(|c| c.is_ascii_lowercase()), "{word}");
        assert!(!words.contains(&word), "{word} names two roles");
        words.push(word);
    }
    assert_eq!(Role::parse("Button"), None);
    assert_eq!(Role::parse(""), None);

    // The sample, and so the golden files, show every role but the table's,
    // which has a golden file of its own (`snapshot_table`).
    let snapshot = sample();
    let shown = Role::ALL.into_iter().filter(|role| *role != Role::Table);
    for role in shown {
        assert!(
            snapshot
                .elements()
                .iter()
                .any(|element| element.role == role),
            "the sample has no {}",
            role.word()
        );
    }
}
