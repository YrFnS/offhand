//! Which harnesses are found, and how a settings file is written.

use std::fs;
use std::path::PathBuf;

use super::files::{Found, find};

/// A home folder of a test's own, removed with it.
pub struct Home(pub PathBuf);

impl Home {
    pub fn new(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("offhand-{name}-{}", std::process::id()));
        _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).expect("a folder");
        Self(folder)
    }

    pub fn write(&self, file: &str, text: &str) {
        let file = self.0.join(file);
        fs::create_dir_all(file.parent().expect("a folder")).expect("a folder");
        fs::write(file, text).expect("a file");
    }

    pub fn read(&self, file: &str) -> String {
        fs::read_to_string(self.0.join(file)).expect("a file")
    }

    pub fn find(&self) -> Vec<Found> {
        find(
            Some(&self.0),
            &|_| None,
            "/bin/offhand",
            &["mcp".to_owned()],
        )
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        _ = fs::remove_dir_all(&self.0);
    }
}

fn names(found: &[Found]) -> Vec<&str> {
    found.iter().map(|found| found.harness.name).collect()
}

#[test]
fn a_harness_is_found_by_its_file_or_its_own_folder() {
    let home = Home::new("found");
    assert!(names(&home.find()).is_empty());
    fs::create_dir_all(home.0.join(".cursor")).expect("a folder");
    home.write(".claude.json", "{}");
    home.write(".config/opencode/opencode.json", "{}");
    assert_eq!(names(&home.find()), ["Claude Code", "Cursor", "OpenCode"]);
    // With no home folder there is nowhere to look.
    assert!(find(None, &|_| None, "x", &[]).is_empty());
}

#[test]
fn a_folder_that_a_variable_names_is_the_one_that_counts() {
    let home = Home::new("variable");
    home.write(".codex/config.toml", "");
    home.write("moved/config.toml", "");
    let moved = home.0.join("moved");
    let variable = |name: &str| (name == "CODEX_HOME").then(|| moved.clone().into_os_string());
    let found = find(Some(&home.0), &variable, "x", &[]);
    assert_eq!(names(&found), ["Codex"]);
    assert_eq!(found[0].file, moved.join("config.toml"));
    let empty = find(Some(&home.0), &|_| Some("".into()), "x", &[]);
    assert_eq!(empty[0].file, home.0.join(".codex").join("config.toml"));
}

#[test]
fn every_harness_is_connected_in_its_own_format_and_then_has_it() {
    let home = Home::new("connected");
    home.write(".claude.json", "{\"projects\": {}}");
    home.write(".codex/config.toml", "model = \"x\"\n");
    fs::create_dir_all(home.0.join(".cursor")).expect("a folder");
    home.write(".config/opencode/opencode.json", "{\"theme\": \"x\"}\n");
    for found in home.find() {
        assert!(!found.is_connected());
        found.add().expect("a change");
    }
    let found = home.find();
    assert_eq!(found.len(), 4);
    assert!(found.iter().all(Found::is_connected));
    assert!(
        home.read(".codex/config.toml")
            .starts_with("model = \"x\"\n")
    );
    assert!(home.read(".cursor/mcp.json").contains("mcpServers"));
    // No file of offhand's own is left beside them.
    let beside = fs::read_dir(home.0.join(".codex")).expect("a folder");
    assert_eq!(beside.count(), 1);
}

#[test]
fn a_file_that_changed_since_it_was_shown_is_not_written() {
    let home = Home::new("changed");
    home.write(".claude.json", "{}");
    fs::create_dir_all(home.0.join(".cursor")).expect("a folder");
    let found = home.find();
    home.write(".claude.json", "{\"mine\": 1}");
    home.write(".cursor/mcp.json", "{}");
    for found in &found {
        let error = found.add().expect_err("no change");
        assert!(error.to_string().contains("changed while"), "{error}");
    }
    assert_eq!(home.read(".claude.json"), "{\"mine\": 1}");
    assert_eq!(home.read(".cursor/mcp.json"), "{}");
}

#[cfg(unix)]
#[test]
fn a_private_file_stays_private_and_a_link_stays_a_link() {
    use std::os::unix::fs::{PermissionsExt as _, symlink};

    let home = Home::new("private");
    home.write("dotfiles/claude.json", "{}");
    let real = home.0.join("dotfiles/claude.json");
    fs::set_permissions(&real, fs::Permissions::from_mode(0o600)).expect("permissions");
    symlink(&real, home.0.join(".claude.json")).expect("a link");
    home.find()[0].add().expect("a change");
    let link = home.0.join(".claude.json");
    assert!(link.is_symlink());
    assert!(home.read("dotfiles/claude.json").contains("offhand"));
    let mode = fs::metadata(&real).expect("a file").permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
}
