//! Which elements a snapshot prints: the filters, then the size cap.

mod snapshot_sample;

use offhand_core::config::Limits;
use offhand_core::error::ErrorCode;
use offhand_core::perception::{Filter, Role, Snapshot};
use serde_json::Value;
use snapshot_sample::sample;

fn limits(elements: usize) -> Limits {
    Limits {
        snapshot_elements: elements,
        ..Limits::default()
    }
}

/// The ids `filter` keeps.
fn kept(snapshot: &Snapshot, filter: &Filter) -> Vec<u32> {
    let view = snapshot
        .view(filter, &Limits::default())
        .expect("the filter names a known element");
    view.elements().iter().map(|element| element.id).collect()
}

#[test]
fn each_filter_keeps_its_own_elements() {
    let snapshot = sample();
    assert_eq!(kept(&snapshot, &Filter::default()).len(), 26);

    let interactive = Filter {
        interactive: true,
        ..Filter::default()
    };
    assert_eq!(
        kept(&snapshot, &interactive),
        [
            2, 3, 4, 6, 7, 9, 10, 11, 12, 13, 14, 15, 18, 19, 20, 21, 22, 23, 24, 25
        ]
    );

    let subtree = Filter {
        subtree: Some(17),
        ..Filter::default()
    };
    assert_eq!(kept(&snapshot, &subtree), [17, 18, 19]);

    // A name or a value, in any case.
    let text = Filter {
        text: Some("SAM".to_owned()),
        ..Filter::default()
    };
    assert_eq!(kept(&snapshot, &text), [18, 26]);

    let role = Filter {
        role: Some(Role::TextField),
        ..Filter::default()
    };
    assert_eq!(kept(&snapshot, &role), [18, 19]);
    let headings = Filter {
        role: Some(Role::Heading),
        ..Filter::default()
    };
    assert_eq!(kept(&snapshot, &headings), [28]);
}

#[test]
fn filters_combine() {
    let snapshot = sample();
    let checkboxes_in_the_dialog = Filter {
        subtree: Some(16),
        role: Some(Role::CheckBox),
        ..Filter::default()
    };
    assert_eq!(kept(&snapshot, &checkboxes_in_the_dialog), [20, 21]);

    // "Dear Sam," matches the text but has no capability.
    let interactive_sam = Filter {
        interactive: true,
        text: Some("sam".to_owned()),
        ..Filter::default()
    };
    assert_eq!(kept(&snapshot, &interactive_sam), [18]);
}

#[test]
fn a_kept_element_keeps_its_id_and_depth() {
    let snapshot = sample();
    let filter = Filter {
        text: Some("sam".to_owned()),
        ..Filter::default()
    };
    let view = snapshot
        .view(&filter, &Limits::default())
        .expect("no subtree is named");
    let user = view.elements()[0];
    assert_eq!(Some(user), snapshot.element(18));
    assert_eq!((user.id, user.depth), (18, 3));
    assert_eq!(
        view.to_text(),
        "#18 field \"User\"=\"sam\" focused set focus\n#26 text \"Dear Sam,\"\n"
    );
    assert_eq!(view.to_json()["elements"][0]["id"], 18);
    assert_eq!(view.to_json()["elements"][0]["depth"], 3);
}

#[test]
fn an_unknown_subtree_id_is_invalid_args() {
    let snapshot = sample();
    for id in [0, 29, u32::MAX] {
        let filter = Filter {
            subtree: Some(id),
            ..Filter::default()
        };
        let error = snapshot
            .view(&filter, &Limits::default())
            .expect_err("the sample has elements 1 to 28");
        assert_eq!(error.code, ErrorCode::InvalidArgs);
        assert_eq!(error.message, format!("the snapshot has no element #{id}"));
    }
}

#[test]
fn a_cut_snapshot_is_the_golden_file_and_says_where_it_was_cut() {
    let snapshot = sample();
    let interactive = Filter {
        interactive: true,
        ..Filter::default()
    };
    // The cap counts what the filter kept, not the whole tree.
    let view = snapshot
        .view(&interactive, &limits(4))
        .expect("no subtree is named");
    let golden = include_str!("golden/snapshot_cut.txt").replace("\r\n", "\n");
    assert_eq!(view.to_text(), golden);
    // Only #18 has a place inside the window.
    assert_eq!(view.elements().len(), 1);
    assert_eq!(view.total(), 20);
    assert_eq!(view.cut_after(), Some(18));

    let json = view.to_json();
    assert_eq!(json["elements"].as_array().map(Vec::len), Some(1));
    assert_eq!(json["total"], 20);
    assert_eq!(json["cut_after"], 18);
    assert_eq!(json["outside_view"], 19);
}

#[test]
fn the_cap_cuts_only_when_there_are_more_elements() {
    let snapshot = sample();
    let all = Filter::default();

    let exact = snapshot
        .view(&all, &limits(26))
        .expect("no subtree is named");
    assert_eq!(exact.cut_after(), None);
    assert_eq!(exact.to_text().lines().count(), 26);
    assert_eq!(exact.to_json()["cut_after"], Value::Null);

    let short = snapshot
        .view(&all, &limits(25))
        .expect("no subtree is named");
    // The window and #18 are on screen.
    assert_eq!(short.cut_after(), Some(18));
    assert_eq!(
        short.to_text().lines().last(),
        Some(
            "2 of 26 elements shown, the rest are outside the visible part: \
             scroll, or ask by text, role or within"
        )
    );
    assert_eq!(short.to_json()["total"], 26);
}

#[test]
fn the_text_filter_folds_case_beyond_lowercase() {
    use offhand_core::platform::{ElementHandle, RawElement};

    let street = RawElement::new(ElementHandle(1), Role::Button, "Straße");
    let snapshot = Snapshot::from_tree(street);
    for text in ["STRASSE", "strasse", "straße"] {
        let filter = Filter {
            text: Some(text.to_owned()),
            ..Filter::default()
        };
        assert_eq!(kept(&snapshot, &filter), [1], "{text}");
    }
}
