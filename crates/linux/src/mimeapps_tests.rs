use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use crate::desktop_entry::Entry;
use crate::installed::Found;
use crate::mimeapps::{LIST_BYTES, Lists, handler};
use crate::xdg::Places;

const KIND: &str = "inode/directory";

/// Folders of this test's own, removed at the end: two config folders and
/// two data folders, the first of each the more preferred.
struct Scratch {
    root: PathBuf,
    places: Places,
}

impl Scratch {
    fn new(test: &str) -> Self {
        let name = format!("offhand-mimeapps-{}-{test}", std::process::id());
        let root = std::env::temp_dir().join(name);
        _ = fs::remove_dir_all(&root);
        let at = |name: &str| root.join(name);
        let places = Places {
            config: vec![at("config-home"), at("config-dir")],
            data: vec![at("data-home"), at("data-dir")],
            desktops: vec!["GNOME".to_owned()],
            ..Places::default()
        };
        Self { root, places }
    }

    /// Writes `text` as the file `name` in the config folder `at`.
    fn config(&self, at: usize, name: &str, text: &str) {
        let folder = &self.places.config[at];
        fs::create_dir_all(folder).unwrap();
        fs::write(folder.join(name), text).unwrap();
    }

    /// Writes `text` as the file `name` in the `applications` folder of
    /// the data folder `at`.
    fn data(&self, at: usize, name: &str, text: &str) {
        let folder = self.places.data[at].join("applications");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join(name), text).unwrap();
    }

    fn handler(&self, apps: &BTreeMap<String, Found>) -> Option<String> {
        handler(&self.places, apps, KIND)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        _ = fs::remove_dir_all(&self.root);
    }
}

/// An app with the id `id` in the data folder `level`, which says it opens
/// the kinds `kinds`.
fn app(apps: &mut BTreeMap<String, Found>, id: &str, level: usize, kinds: &str, extra: &str) {
    let text = format!(
        "[Desktop Entry]\nType=Application\nName={id}\nExec=app %U\nMimeType={kinds}\n{extra}"
    );
    let found = Found {
        level,
        file: PathBuf::from(format!("/nowhere/{id}")),
        entry: Entry::parse(&text),
    };
    apps.insert(id.to_owned(), found);
}

fn defaults(ids: &str) -> String {
    format!("[Default Applications]\n{KIND}={ids}\n")
}

#[test]
fn a_list_file_keeps_its_three_groups_in_order() {
    let lists = Lists::parse(
        "[Default Applications]\nx-scheme-handler/https = b.desktop;a.desktop;\n\
         x-scheme-handler/https=later.desktop\n[Added Associations]\ntext/plain=c.desktop;\n\
         [Other]\ntext/plain=d.desktop\n[Removed Associations]\ntext/plain=e.desktop\n",
    );
    assert_eq!(
        lists.default["x-scheme-handler/https"],
        ["b.desktop", "a.desktop"]
    );
    assert_eq!(lists.added["text/plain"], ["c.desktop"]);
    assert_eq!(lists.removed["text/plain"], ["e.desktop"]);
}

#[test]
fn the_first_default_that_is_installed_and_associated_counts_in_file_order() {
    let scratch = Scratch::new("order");
    let mut apps = BTreeMap::new();
    for id in ["a.desktop", "b.desktop", "c.desktop", "d.desktop"] {
        app(&mut apps, id, 1, KIND, "");
    }
    app(&mut apps, "hidden.desktop", 1, KIND, "Hidden=true");
    app(&mut apps, "other.desktop", 1, "text/plain", "");
    scratch.data(1, "mimeapps.list", &defaults("d.desktop"));
    assert_eq!(scratch.handler(&apps).as_deref(), Some("d.desktop"));
    scratch.config(1, "mimeapps.list", &defaults("c.desktop"));
    assert_eq!(scratch.handler(&apps).as_deref(), Some("c.desktop"));
    scratch.config(1, "gnome-mimeapps.list", &defaults("b.desktop"));
    assert_eq!(scratch.handler(&apps).as_deref(), Some("b.desktop"));
    // Not installed, hidden or not associated: the next one is taken.
    scratch.config(
        0,
        "mimeapps.list",
        &defaults("gone.desktop;hidden.desktop;other.desktop;a.desktop"),
    );
    assert_eq!(scratch.handler(&apps).as_deref(), Some("a.desktop"));
    scratch.config(0, "gnome-mimeapps.list", &defaults("gone.desktop"));
    assert_eq!(scratch.handler(&apps).as_deref(), Some("a.desktop"));
}

#[test]
fn without_a_default_the_most_preferred_association_counts() {
    let scratch = Scratch::new("associated");
    let mut apps = BTreeMap::new();
    app(&mut apps, "home.desktop", 0, KIND, "");
    app(&mut apps, "plain.desktop", 1, "", "");
    app(&mut apps, "system.desktop", 1, KIND, "");
    assert_eq!(scratch.handler(&apps).as_deref(), Some("home.desktop"));
    // An addition in a config folder comes before every desktop file.
    scratch.config(
        1,
        "mimeapps.list",
        &format!("[Added Associations]\n{KIND}=plain.desktop;\n"),
    );
    assert_eq!(scratch.handler(&apps).as_deref(), Some("plain.desktop"));
    // A removal in a more preferred file takes it away, and the desktop
    // files after it.
    scratch.config(
        0,
        "mimeapps.list",
        &format!("[Removed Associations]\n{KIND}=plain.desktop;home.desktop;\n"),
    );
    assert_eq!(scratch.handler(&apps).as_deref(), Some("system.desktop"));
    // A file for one desktop adds and removes nothing.
    scratch.config(
        0,
        "gnome-mimeapps.list",
        &format!("[Added Associations]\n{KIND}=plain.desktop;\n"),
    );
    assert_eq!(scratch.handler(&apps).as_deref(), Some("system.desktop"));
}

#[test]
fn an_app_that_is_hidden_or_not_there_is_never_the_app_for_a_kind() {
    let scratch = Scratch::new("usable");
    let mut apps = BTreeMap::new();
    app(&mut apps, "hidden.desktop", 0, KIND, "Hidden=true");
    let absent = "TryExec=/nowhere/offhand-missing";
    app(&mut apps, "absent.desktop", 0, KIND, absent);
    // Neither by what its own file says it opens,
    assert_eq!(scratch.handler(&apps), None);
    // nor added by a list, nor set as the default by one.
    let ids = "hidden.desktop;absent.desktop;";
    let lists = format!("[Added Associations]\n{KIND}={ids}\n{}", defaults(ids));
    scratch.config(0, "mimeapps.list", &lists);
    assert_eq!(scratch.handler(&apps), None);
    app(&mut apps, "system.desktop", 1, KIND, "");
    assert_eq!(scratch.handler(&apps).as_deref(), Some("system.desktop"));
}

#[test]
fn a_list_longer_than_the_limit_counts_as_not_there() {
    let scratch = Scratch::new("limit");
    let mut apps = BTreeMap::new();
    app(&mut apps, "first.desktop", 1, KIND, "");
    app(&mut apps, "second.desktop", 1, KIND, "");
    let sized = |bytes: u64| {
        let mut text = format!("{}#", defaults("second.desktop"));
        let more = usize::try_from(bytes).unwrap() - text.len();
        text.push_str(&"x".repeat(more));
        text
    };
    scratch.config(0, "mimeapps.list", &sized(LIST_BYTES));
    assert_eq!(scratch.handler(&apps).as_deref(), Some("second.desktop"));
    scratch.config(0, "mimeapps.list", &sized(LIST_BYTES + 1));
    assert_eq!(scratch.handler(&apps).as_deref(), Some("first.desktop"));
}

#[test]
fn a_change_in_a_data_folder_skips_an_app_of_a_more_preferred_one() {
    let scratch = Scratch::new("levels");
    let mut apps = BTreeMap::new();
    app(&mut apps, "home.desktop", 0, "", "");
    app(&mut apps, "system.desktop", 1, "", "");
    let added = format!("[Added Associations]\n{KIND}=home.desktop;system.desktop;\n");
    scratch.data(1, "mimeapps.list", &added);
    assert_eq!(scratch.handler(&apps).as_deref(), Some("system.desktop"));
}

#[test]
fn nothing_set_or_associated_is_no_handler() {
    let scratch = Scratch::new("none");
    let mut apps = BTreeMap::new();
    app(&mut apps, "text.desktop", 1, "text/plain", "");
    assert_eq!(scratch.handler(&apps), None);
    scratch.config(0, "mimeapps.list", &defaults("text.desktop"));
    assert_eq!(scratch.handler(&apps), None);
}
