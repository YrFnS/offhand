//! Which files under an `applications` folder count as entries, read from
//! folders of a test's own: nothing here is started.

use std::fs;
use std::os::unix::fs::symlink;

use offhand_core::error::ErrorCode;

use crate::installed::{DEPTH, ENTRY_BYTES, all};
use crate::open_tests::{Scratch, launched};

/// The ids found in the folders of `scratch`.
fn ids(scratch: &Scratch) -> Vec<String> {
    all(&scratch.places).into_keys().collect()
}

/// An entry called `Big` of `bytes` bytes in all, its last line a comment.
fn sized(bytes: u64, keys: &str) -> String {
    let mut text = format!("[Desktop Entry]\nType=Application\nName=Big\n{keys}\n#");
    let more = usize::try_from(bytes).unwrap() - text.len();
    text.push_str(&"x".repeat(more));
    text
}

#[test]
fn an_entry_longer_than_the_limit_is_not_read_and_one_at_the_limit_is() {
    let scratch = Scratch::new("limit");
    let big = scratch.program("big");
    let file = scratch.root.join("data/applications/big.desktop");
    fs::write(&file, sized(ENTRY_BYTES, "Exec=big")).unwrap();
    assert_eq!(scratch.app("Big"), Ok(launched(big, &[])));
    fs::write(&file, sized(ENTRY_BYTES + 1, "Exec=big")).unwrap();
    assert_eq!(scratch.app("Big").unwrap_err().0, ErrorCode::InvalidCommand);
    // Its id is taken all the same, by an entry that says nothing.
    assert_eq!(ids(&scratch), ["big.desktop"]);
    assert_eq!(all(&scratch.places)["big.desktop"].entry.name, "");
}

#[test]
fn a_preferred_file_that_is_no_entry_still_takes_its_id() {
    let scratch = Scratch::new("taken");
    let gone = scratch.program("gone");
    scratch.entry_in("system", "gone.desktop", "Name=Gone\nExec=gone");
    assert_eq!(scratch.app("Gone"), Ok(launched(gone, &[])));
    let home = scratch.root.join("data/applications/gone.desktop");
    let hidden = "[Desktop Entry]\nType=Application\nName=Gone\nHidden=true\n";
    // A copy that hides the app, with one byte that is not UTF-8 after it;
    // one that hides it past the limit of what is read; a link to nothing.
    let mut bad_byte = hidden.as_bytes().to_vec();
    bad_byte.push(0xff);
    let mut long = sized(ENTRY_BYTES, "Exec=gone");
    long.push_str("\nHidden=true\n");
    for copy in [bad_byte, long.into_bytes()] {
        fs::write(&home, copy).unwrap();
        let (code, message) = scratch.app("Gone").unwrap_err();
        assert_eq!(code, ErrorCode::InvalidCommand, "{message}");
    }
    fs::remove_file(&home).unwrap();
    symlink(scratch.root.join("nowhere"), &home).unwrap();
    assert_eq!(
        scratch.app("Gone").unwrap_err().0,
        ErrorCode::InvalidCommand
    );
}

#[test]
fn a_link_to_a_folder_is_not_followed_and_a_link_to_a_file_is_read() {
    let scratch = Scratch::new("links");
    let apps = scratch.root.join("data/applications");
    scratch.entry("editor.desktop", "Name=Editor\nExec=editor");
    // Followed, four links to the folder itself would give this one file
    // thousands of ids.
    for name in ["a", "b", "c", "d"] {
        symlink(".", apps.join(name)).unwrap();
    }
    symlink(&apps, apps.join("whole")).unwrap();
    symlink(apps.join("editor.desktop"), apps.join("linked.desktop")).unwrap();
    assert_eq!(ids(&scratch), ["editor.desktop", "linked.desktop"]);
    assert_eq!(all(&scratch.places)["linked.desktop"].entry.name, "Editor");
}

#[test]
fn files_are_looked_for_some_folders_deep_and_no_deeper() {
    let scratch = Scratch::new("depth");
    let at_limit = "d/".repeat(DEPTH);
    scratch.entry(&format!("{at_limit}in.desktop"), "Name=In\nExec=in");
    scratch.entry(&format!("{at_limit}d/out.desktop"), "Name=Out\nExec=out");
    assert_eq!(ids(&scratch), [format!("{}in.desktop", "d-".repeat(DEPTH))]);
}

#[test]
fn only_a_file_named_as_an_entry_is_read() {
    let scratch = Scratch::new("names");
    scratch.entry("editor.desktop", "Name=Editor\nExec=editor");
    for name in ["notes.txt", "desktop", "old.desktop.bak", "sub/readme"] {
        scratch.entry(name, "Name=Other\nExec=other");
    }
    assert_eq!(ids(&scratch), ["editor.desktop"]);
}
