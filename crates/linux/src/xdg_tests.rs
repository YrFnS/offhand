use std::collections::HashMap;
use std::ffi::OsString;
use std::path::PathBuf;

use crate::xdg::Places;

fn places(vars: &[(&str, &str)]) -> Places {
    let vars: HashMap<&str, OsString> = vars
        .iter()
        .map(|(name, value)| (*name, OsString::from(value)))
        .collect();
    Places::from_vars(|name| vars.get(name).cloned())
}

fn paths(paths: &[&str]) -> Vec<PathBuf> {
    paths.iter().map(PathBuf::from).collect()
}

#[test]
fn unset_and_empty_variables_take_the_defaults_of_the_specification() {
    let found = places(&[("HOME", "/home/sam"), ("XDG_DATA_DIRS", "")]);
    assert_eq!(
        found.data,
        paths(&["/home/sam/.local/share", "/usr/local/share/", "/usr/share/"])
    );
    assert_eq!(found.config, paths(&["/home/sam/.config", "/etc/xdg"]));
    assert!(found.desktops.is_empty());
    assert!(found.path.is_empty());
}

#[test]
fn set_variables_count_and_relative_paths_are_left_out() {
    let found = places(&[
        ("HOME", "/home/sam"),
        ("XDG_DATA_HOME", "/data/home"),
        ("XDG_DATA_DIRS", "/a:relative:/b:/a"),
        ("XDG_CONFIG_HOME", "config"),
        ("XDG_CONFIG_DIRS", "/etc/one:/etc/two"),
        ("XDG_CURRENT_DESKTOP", "ubuntu:GNOME:"),
        ("PATH", "/usr/bin:bin:/bin"),
    ]);
    assert_eq!(found.data, paths(&["/data/home", "/a", "/b"]));
    assert_eq!(found.config, paths(&["/etc/one", "/etc/two"]));
    assert_eq!(found.desktops, ["ubuntu", "GNOME"]);
    assert_eq!(found.path, paths(&["/usr/bin", "/bin"]));
}

#[test]
fn without_a_home_the_folders_under_it_are_not_guessed() {
    let found = places(&[("HOME", "relative")]);
    assert_eq!(found.data, paths(&["/usr/local/share/", "/usr/share/"]));
    assert_eq!(found.config, paths(&["/etc/xdg"]));
}
