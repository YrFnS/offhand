//! Enforces the code rules in `AGENTS.md` that the compiler cannot.

use std::fs;
use std::path::{Path, PathBuf};

const LINE_LIMIT: usize = 400;

/// Marks of OS-specific code, which belongs in a platform crate.
const OS_MARKS: [&str; 5] = ["target_os", "target_family", "std::os::", "windows", "unix"];

/// True for a line that compiles or runs differently per OS.
fn is_os_specific(line: &str) -> bool {
    let conditional = line.contains("cfg") || line.contains("use ");
    conditional && OS_MARKS.iter().any(|mark| line.contains(mark))
}

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("the core crate sits two folders below the workspace root")
        .to_path_buf()
}

fn rust_files(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).expect("a readable source folder") {
        let path = entry.expect("a readable folder entry").path();
        if path.is_dir() {
            if path.file_name().is_some_and(|name| name != "target") {
                rust_files(&path, found);
            }
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }
}

fn files_under(relative: &str) -> Vec<(PathBuf, String)> {
    let mut paths = Vec::new();
    rust_files(&workspace().join(relative), &mut paths);
    assert!(!paths.is_empty(), "no Rust files under {relative}");
    paths
        .into_iter()
        .map(|path| {
            let text = fs::read_to_string(&path).expect("a readable source file");
            (path, text)
        })
        .collect()
}

#[test]
fn every_rust_file_fits_the_line_cap() {
    let long: Vec<String> = files_under("crates")
        .iter()
        .filter(|(_, text)| text.lines().count() > LINE_LIMIT)
        .map(|(path, text)| format!("{}: {} lines", path.display(), text.lines().count()))
        .collect();
    assert!(long.is_empty(), "over {LINE_LIMIT} lines: {long:#?}");
}

#[test]
fn core_holds_no_os_specific_code() {
    let marked: Vec<String> = files_under("crates/core/src")
        .iter()
        .filter(|(_, text)| text.lines().any(is_os_specific))
        .map(|(path, _)| path.display().to_string())
        .collect();
    assert!(marked.is_empty(), "OS-specific code in core: {marked:#?}");
}

#[test]
fn core_depends_on_no_other_workspace_crate() {
    let manifest =
        fs::read_to_string(workspace().join("crates/core/Cargo.toml")).expect("the core manifest");
    // In any section: a dependency key of ours, or a dependency by path.
    let depends_on_ours = manifest.lines().any(|line| {
        let line = line.replace(' ', "");
        line.starts_with("offhand") || line.contains("path=")
    });
    assert!(
        !depends_on_ours,
        "core must not depend on a platform crate or the binary"
    );
}

/// The screen shows the desktop that takes input, and offhand never makes
/// another desktop that one: no file names the Windows call that would, or
/// the access right it needs, in any case of letters. The name is put
/// together here, so that this file does not hold it either.
#[test]
fn nothing_changes_the_desktop_the_screen_shows() {
    let call = ["switch", "desktop"].concat();
    let naming: Vec<String> = files_under("crates")
        .iter()
        .filter(|(_, text)| text.to_lowercase().contains(&call))
        .map(|(path, _)| path.display().to_string())
        .collect();
    assert!(
        naming.is_empty(),
        "the input desktop is changed: {naming:#?}"
    );
}
