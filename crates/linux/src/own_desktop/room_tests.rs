//! The folder of a desktop: what its key file and its address say, and that
//! taking it away touches nothing on another device.

use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::path::Path;

use super::room::{Room, address, entry, left_behind, sweep};
use super::server::{Programs, find};
use super::{marked, start};
use crate::open_tests::Scratch;
use offhand_core::error::ErrorCode;

#[test]
fn a_room_is_its_users_alone_and_goes_with_what_is_in_it() {
    let (one, other) = (Room::make().unwrap(), Room::make().unwrap());
    assert_ne!(one.folder(), other.folder());
    assert_ne!(one.key(), other.key());
    let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(one.folder()), 0o700);
    assert_eq!(mode(&one.key_file()), 0o600);
    fs::create_dir(one.folder().join("at-spi")).unwrap();
    fs::write(one.folder().join("at-spi/bus_0"), "").unwrap();
    let folder = one.folder().to_owned();
    drop(one);
    assert!(!folder.exists());
}

#[test]
fn the_key_is_good_for_any_display_of_any_computer() {
    let expected = [
        &[0xff, 0xff, 0, 0, 0, 0, 0, 18][..],
        b"MIT-MAGIC-COOKIE-1",
        &[0, 2, 7, 9],
    ];
    assert_eq!(entry(&[7, 9]), expected.concat());
}

#[test]
fn an_address_names_an_odd_path_as_d_bus_does() {
    assert_eq!(address(Path::new("/run/x-1/bus")), "unix:path=/run/x-1/bus");
    assert_eq!(address(Path::new("/a b,c/bus")), "unix:path=/a%20b%2cc/bus");
}

#[test]
fn nothing_behind_a_link_or_on_another_device_is_taken_away() {
    let scratch = Scratch::new("sweep");
    let (room, kept) = (scratch.root.join("room"), scratch.root.join("kept"));
    fs::create_dir_all(room.join("in")).unwrap();
    fs::create_dir_all(&kept).unwrap();
    fs::write(kept.join("theirs"), "x").unwrap();
    symlink(&kept, room.join("in/link")).unwrap();
    let device = fs::metadata(&room).unwrap().dev();
    // As when every file in it were on a device mounted there.
    sweep(&room, device + 1, 8);
    assert!(room.join("in/link").exists());
    sweep(&room, device, 8);
    assert!(!room.exists());
    assert!(kept.join("theirs").exists());
}

#[test]
fn the_folder_of_an_offhand_that_was_killed_goes_with_the_next_one() {
    let scratch = Scratch::new("left");
    // No process has an id this large: the kernel gives none above 4,194,304.
    let dead = "offhand-desktop-4999999-0";
    let alive = format!("offhand-desktop-{}-7", std::process::id());
    let other = "offhand-desktop-mine";
    for name in [dead, &alive, other] {
        fs::create_dir(scratch.root.join(name)).unwrap();
        fs::write(scratch.root.join(name).join("key"), "").unwrap();
    }
    let link = scratch.root.join("offhand-desktop-4999998-0");
    symlink(scratch.root.join(other), link).unwrap();
    left_behind(&scratch.root);
    assert!(!scratch.root.join(dead).exists());
    assert!(scratch.root.join(alive).join("key").exists());
    assert!(scratch.root.join(other).join("key").exists());
}

#[test]
fn a_program_that_is_not_installed_is_named_and_nothing_is_started() {
    let scratch = Scratch::new("servers");
    let missing = |name: &str| {
        let error = find(&scratch.places).unwrap_err();
        assert_eq!(error.code, ErrorCode::Unsupported);
        let said = format!("no program `{name}` is in a folder of PATH");
        assert!(error.message.contains(&said), "{}", error.message);
        assert!(error.message.contains("offhand installs nothing"));
    };
    missing("Xvfb");
    let server = scratch.program("Xvfb");
    missing("dbus-daemon");
    let bus = scratch.program("dbus-daemon");
    assert_eq!(find(&scratch.places), Ok(Programs { server, bus }));
}

#[test]
fn a_program_is_of_a_desktop_by_the_mark_it_was_started_with() {
    let environ = b"HOME=/root\0OFFHAND_OWN_DESKTOP=offhand-desktop-7-1.3\0A=b\0";
    let mark = "offhand-desktop-7-1";
    assert!(marked::holds(environ, mark, None));
    assert!(marked::holds(environ, mark, Some(3)));
    assert!(!marked::holds(environ, mark, Some(1)));
    assert!(!marked::holds(environ, "offhand-desktop-7", None));
    let other = b"OFFHAND_OWN_DESKTOP=offhand-desktop-7-12.3\0";
    assert!(!marked::holds(other, mark, None));
    assert!(marked::of_any(other) && !marked::of_any(b"HOME=/root\0"));
}

#[test]
fn a_program_that_runs_is_told_by_its_file_or_by_the_path_it_was_started_as() {
    let scratch = Scratch::new("runs");
    let (script, other) = (scratch.program("app"), scratch.program("other"));
    let link = scratch.root.join("bin/link");
    symlink(&script, &link).unwrap();
    let words = |words: &[&str]| words.join("\0").into_bytes();
    let shell = Path::new("/bin/sh");
    assert!(start::runs(&link, Some(&script), b""));
    let as_script = words(&["/bin/sh", "-e", script.to_str().unwrap(), "x"]);
    assert!(start::runs(&script, Some(shell), &as_script));
    assert!(!start::runs(&other, Some(shell), &as_script));
    let given = words(&["/bin/cat", "-n", "-e", script.to_str().unwrap()]);
    assert!(!start::runs(&script, None, &given), "a file it was given");
}
