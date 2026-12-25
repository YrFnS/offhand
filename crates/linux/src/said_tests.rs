//! The words that are asked for after the rest, against an app that says
//! what a word processor, a browser and a toolbar say of their elements.

use offhand_core::perception::Role;
use offhand_core::platform::{ElementHandle, RawElement};
use zbus::Variant;
use zbus::wire::ObjectPath;

use crate::bus::Bus;
use crate::bus_tests::{Fake, LIMIT, back, member};
use crate::tree::{Kept, read_one, read_tree};
use crate::tree_tests::{APP, ENTRY, SHOWN, Thing, flat, node, says};

/// The relations `label for` and `labelled by`.
const LABEL_FOR: u32 = 1;
const LABELLED_BY: u32 = 2;

fn thing(path: &'static str, role: u32, name: &'static str) -> Thing {
    Thing {
        path,
        role,
        name,
        states: SHOWN,
        offers: &["Text"],
        extents: (10, 20, 300, 20),
        ..Thing::default()
    }
}

/// An app of `things`, of which some have a description, and some a relation
/// of this kind to another.
fn app(
    test: &str,
    things: Vec<Thing>,
    described: &'static [(&'static str, &'static str)],
    related: &'static [(&'static str, u32, &'static str)],
) -> Fake {
    Fake::start(test, move |call| {
        let header = call.header();
        let path = header.path()?.as_str();
        let property = call.body().deserialize::<(String, String)>();
        let property = property.map(|(_, property)| property).unwrap_or_default();
        match (member(call).as_str(), property.as_str()) {
            ("Get", "Description") => {
                let found = described.iter().find(|(of, _)| *of == path);
                back(call, &Variant::from(found.map_or("", |(_, says)| says)))
            }
            ("GetRelationSet", _) => {
                let found = related.iter().filter(|(of, ..)| *of == path);
                let related = found.map(|(_, how, to)| {
                    let to = ObjectPath::try_from(*to).expect("a path");
                    (*how, vec![(APP, to)])
                });
                back(call, &related.collect::<Vec<_>>())
            }
            _ => says(&things, call),
        }
    })
}

/// The tree of the app on `fake`, and what a later read of each needs.
fn read(fake: &Fake) -> (RawElement, Vec<Kept>) {
    let mut bus = Bus::open(&fake.door(), LIMIT).expect("the bus");
    read_tree(&mut bus, node("/frame"), 100, &mut 1).expect("the tree is read")
}

/// The name and the value of each element below the frame of `tree`.
fn words(tree: &RawElement) -> Vec<(&str, Option<&str>)> {
    let all = flat(tree).into_iter().skip(1);
    all.map(|one| (one.name.as_str(), one.value.as_deref()))
        .collect()
}

/// Holds every element of `tree` to be read alone as the tree has it.
fn reads_alone_the_same(fake: &Fake, tree: &RawElement, kept: &[Kept]) {
    let mut bus = Bus::open(&fake.door(), LIMIT).expect("the bus");
    for one in flat(tree) {
        let at = usize::try_from(one.handle.0 - 1).expect("a place");
        let alone = read_one(&mut bus, &kept[at], ElementHandle(one.handle.0));
        let alone = alone.expect("the element is read");
        assert_eq!(
            (alone.name, alone.value),
            (one.name.clone(), one.value.clone())
        );
    }
}

#[test]
fn a_document_holds_its_text_with_the_words_of_the_links_in_it() {
    let paragraph = |path, text, children| Thing {
        text,
        children,
        ..thing(path, 73, "")
    };
    let things = vec![
        Thing {
            children: &["/plain", "/linked", "/torn", "/said", "/shell", "/empty"],
            ..thing("/frame", 23, "Letter")
        },
        paragraph("/plain", "Dear Sir,", &[]),
        paragraph(
            "/linked",
            "See \u{fffc} and \u{fffc}.",
            &["/linked/one", "/linked/two"],
        ),
        thing("/linked/one", 88, "the plan"),
        thing("/linked/two", 88, "the map"),
        // Nothing says which of two links the one mark stands for.
        paragraph("/torn", "\u{fffc}Yours", &["/torn/one", "/torn/two"]),
        thing("/torn/one", 88, "one"),
        thing("/torn/two", 88, "two"),
        // A browser lists the words of a paragraph as an element of its own.
        paragraph("/said", "Once", &["/said/words"]),
        Thing {
            text: "Once",
            ..thing("/said/words", 116, "Once")
        },
        // A terminal, which is no text of core's: what it holds is its value.
        Thing {
            text: "$ ls",
            ..thing("/shell", 60, "")
        },
        paragraph("/empty", " \u{fffc} ", &["/empty/one"]),
        thing("/empty/one", 88, "home"),
    ];
    let fake = app("words-text", things, &[], &[]);
    let (tree, kept) = read(&fake);
    let expected = [
        ("Dear Sir,", None),
        ("See the plan and the map.", None),
        ("the plan", None),
        ("the map", None),
        ("Yours", None),
        ("one", None),
        ("two", None),
        ("", None),
        ("Once", None),
        ("", Some("$ ls")),
        ("", None),
        ("home", None),
    ];
    assert_eq!(words(&tree), expected);
    reads_alone_the_same(&fake, &tree, &kept);
}

#[test]
fn what_is_inside_a_field_is_the_fields_to_say() {
    let field = |path, role, text, children| Thing {
        states: ENTRY,
        offers: &["Text", "EditableText"],
        text,
        children,
        ..thing(path, role, "")
    };
    let inside = |path| Thing {
        text: "hunter2",
        ..thing(path, 73, "")
    };
    let things = vec![
        Thing {
            children: &["/note", "/secret"],
            ..thing("/frame", 23, "Form")
        },
        field("/note", 79, "see \u{fffc}", &["/note/line"]),
        inside("/note/line"),
        field("/secret", 40, "hunter2", &["/secret/line"]),
        inside("/secret/line"),
    ];
    let fake = app("words-field", things, &[], &[]);
    let (tree, _) = read(&fake);
    let expected = [("", Some("see ")), ("", None), ("", None), ("", None)];
    assert_eq!(words(&tree), expected);
    let asked = |path: &str| fake.calls().contains(&format!("{APP} {path} GetText"));
    assert!(asked("/note") && !asked("/note/line"));
    assert!(!asked("/secret") && !asked("/secret/line"));
}

#[test]
fn a_control_without_a_name_goes_by_its_label_or_else_by_its_description() {
    let button = |path, name| Thing {
        offers: &["Action"],
        actions: &["click"],
        ..thing(path, 43, name)
    };
    let things = vec![
        Thing {
            children: &["/label", "/entry", "/secret", "/tip", "/named", "/box"],
            ..thing("/frame", 23, "Form")
        },
        thing("/label", 29, "Card number"),
        Thing {
            states: ENTRY,
            offers: &["Text", "EditableText"],
            text: "4111",
            ..thing("/entry", 79, "")
        },
        Thing {
            states: ENTRY,
            ..thing("/secret", 40, "")
        },
        button("/tip", ""),
        button("/named", "Save"),
        Thing {
            offers: &[],
            states: 1 << 25 | 1 << 30,
            ..thing("/box", 39, "")
        },
    ];
    let described = &[
        ("/tip", "Delete the draft"),
        ("/entry", "as on the front"),
        ("/named", "Saves the draft"),
        ("/box", "a layout box"),
    ];
    let related = &[
        ("/label", LABEL_FOR, "/entry"),
        ("/entry", LABELLED_BY, "/label"),
        ("/secret", LABELLED_BY, "/label"),
        // It is another's label, and has none itself.
        ("/tip", LABEL_FOR, "/entry"),
    ];
    let fake = app("words-name", things, described, related);
    let (tree, kept) = read(&fake);
    let expected = [
        ("Card number", None),
        ("Card number", Some("4111")),
        ("Card number", None),
        ("Delete the draft", None),
        ("Save", None),
        ("", None),
    ];
    assert_eq!(words(&tree), expected);
    let entry = &tree.children[1];
    assert_eq!(entry.role, Role::TextField);
    // Core never prints what is in it, as it is known by its label now.
    assert!(entry.hides_its_text());
    reads_alone_the_same(&fake, &tree, &kept);
    // Nothing is asked of what has a name, nor of what nobody acts on.
    let calls = fake.calls();
    let asked = |path: &str| calls.contains(&format!("{APP} {path} GetRelationSet"));
    assert!(asked("/entry") && !asked("/named") && !asked("/box") && !asked("/label"));
}
