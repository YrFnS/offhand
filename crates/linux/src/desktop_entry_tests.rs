use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::desktop_entry::{Entry, list, unescape};
use crate::xdg::Places;

#[test]
fn only_the_first_desktop_entry_group_is_read() {
    let entry = Entry::parse(
        "# a comment\nName=Before any group\n\
         [Desktop Action new]\nName=An action\nExec=action\n\
         [Desktop Entry]\nType=Application\nName = Text Editor \nExec=editor %U\n\
         [Other]\nName=Other\n\
         [Desktop Entry]\nName=A second group\n",
    );
    assert_eq!(entry.kind, "Application");
    assert_eq!(entry.name, "Text Editor ");
    assert_eq!(entry.exec.as_deref(), Some("editor %U"));
}

#[test]
fn a_second_desktop_entry_group_adds_no_key() {
    let entry = Entry::parse(
        "[Desktop Entry]\nType=Application\nName=App\n\
         [Other]\nIcon=other\n\
         [Desktop Entry]\nExec=second\nHidden=true\nTerminal=true\n",
    );
    assert_eq!(entry.name, "App");
    assert_eq!(entry.exec, None);
    assert_eq!(entry.icon, None);
    assert!(!entry.hidden);
    assert!(!entry.terminal);
}

#[test]
fn an_entry_of_many_keys_is_read_in_one_pass() {
    // As many keys as the most bytes of an entry hold, about 32,000. Each
    // compared with every one before it, that took seconds; in one pass it
    // takes a few milliseconds.
    let mut text = String::from("[Desktop Entry]\nName=Many\n");
    let mut key = 0;
    while text.len() < 256 * 1024 {
        text.push_str(&format!("k{key:05}=\n"));
        key += 1;
    }
    text.push_str("Exec=last\n");
    let start = Instant::now();
    let entry = Entry::parse(&text);
    let took = start.elapsed();
    assert_eq!(entry.exec.as_deref(), Some("last"));
    assert!(took < Duration::from_secs(1), "{key} keys took {took:?}");
}

#[test]
fn a_name_with_a_locale_is_not_read_and_the_first_key_counts() {
    let entry = Entry::parse(
        "[Desktop Entry]\nName[de]=Texteditor\nName=Editor\nName=Later\nName[fr]=Éditeur\n",
    );
    assert_eq!(entry.name, "Editor");
}

#[test]
fn booleans_are_true_only_when_written_so() {
    let entry = Entry::parse(
        "[Desktop Entry]\nNoDisplay=true\nHidden=True\nTerminal=1\nDBusActivatable=true\n",
    );
    assert!(entry.no_display);
    assert!(!entry.hidden);
    assert!(!entry.terminal);
    assert!(entry.dbus_activatable);
}

#[test]
fn string_escapes_are_undone() {
    assert_eq!(unescape(r"a\sb\tc\nd\re\\f"), "a b\tc\nd\re\\f");
    // An escape the specification does not list stays as it is, for the
    // quoting of `Exec` to read.
    assert_eq!(unescape(r#"say \"hi\" \$"#), r#"say \"hi\" \$"#);
    assert_eq!(unescape(r"ends\"), r"ends\");
}

#[test]
fn a_list_is_split_at_semicolons_that_no_backslash_escapes() {
    assert_eq!(list("GNOME;KDE;"), ["GNOME", "KDE"]);
    assert_eq!(list(r"a\;b;c"), ["a;b", "c"]);
    assert_eq!(list(r"back\\;slash"), ["back\\", "slash"]);
    assert_eq!(list(";;x"), ["x"]);
    assert!(list("").is_empty());
}

fn places(desktops: &[&str], path: Vec<PathBuf>) -> Places {
    Places {
        desktops: desktops.iter().map(|name| (*name).to_owned()).collect(),
        path,
        ..Places::default()
    }
}

fn app(extra: &str) -> Entry {
    Entry::parse(&format!(
        "[Desktop Entry]\nType=Application\nName=App\nExec=app\n{extra}"
    ))
}

#[test]
fn only_a_shown_application_is_listed() {
    let anywhere = places(&["GNOME"], Vec::new());
    assert!(app("").listed(&anywhere));
    assert!(!app("NoDisplay=true").listed(&anywhere));
    assert!(app("NoDisplay=true").installed(&anywhere));
    assert!(!app("Hidden=true").installed(&anywhere));
    let link = Entry::parse("[Desktop Entry]\nType=Link\nName=App\nURL=https://example.com\n");
    assert!(!link.installed(&anywhere));
    assert!(!Entry::parse("[Desktop Entry]\nType=Application\nExec=app\n").listed(&anywhere));
}

#[test]
fn only_show_in_and_not_show_in_follow_the_current_desktops() {
    let gnome = places(&["ubuntu", "GNOME"], Vec::new());
    let none = places(&[], Vec::new());
    assert!(app("OnlyShowIn=KDE;GNOME;").listed(&gnome));
    assert!(!app("OnlyShowIn=KDE;").listed(&gnome));
    assert!(!app("OnlyShowIn=GNOME;").listed(&none));
    assert!(!app("NotShowIn=GNOME;").listed(&gnome));
    assert!(app("NotShowIn=KDE;").listed(&gnome));
    assert!(app("NotShowIn=GNOME;").listed(&none));
    // The names are compared as written.
    assert!(!app("OnlyShowIn=gnome;").listed(&gnome));
}

#[test]
fn try_exec_must_name_an_executable_file() {
    let folder = std::env::temp_dir().join(format!("offhand-tryexec-{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    let runs = folder.join("runs");
    let plain = folder.join("plain");
    fs::write(&runs, "").unwrap();
    fs::write(&plain, "").unwrap();
    fs::set_permissions(&runs, fs::Permissions::from_mode(0o755)).unwrap();
    fs::set_permissions(&plain, fs::Permissions::from_mode(0o644)).unwrap();
    let with_path = places(&[], vec![folder.clone()]);
    let try_exec = |program: &str| app(&format!("TryExec={program}"));
    assert!(try_exec(runs.to_str().unwrap()).installed(&with_path));
    assert!(try_exec("runs").installed(&with_path));
    assert!(!try_exec("runs").installed(&places(&[], Vec::new())));
    assert!(!try_exec(plain.to_str().unwrap()).installed(&with_path));
    assert!(!try_exec("missing").installed(&with_path));
    assert!(!try_exec("./runs").installed(&with_path));
    assert!(try_exec("").installed(&with_path));
    fs::remove_dir_all(&folder).unwrap();
}
