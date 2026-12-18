use std::path::PathBuf;

use offhand_core::error::ErrorCode;

use crate::bus_address::door;
use crate::local::Door;

fn file(path: &str) -> Result<Door, ErrorCode> {
    Ok(Door::File(PathBuf::from(path)))
}

fn named(addresses: &str) -> Result<Door, ErrorCode> {
    door(addresses, None).map_err(|refused| refused.code)
}

#[test]
fn the_session_bus_of_the_runtime_folder_is_taken_where_there_is_such_a_folder() {
    let within = |addresses: &str| {
        let found = door(addresses, Some("/run/user/7"));
        found.map_err(|refused| refused.code)
    };
    assert_eq!(within("unix:runtime=yes"), file("/run/user/7/bus"));
    let second = "tcp:host=a,port=1;unix:runtime=yes";
    assert_eq!(within(second), file("/run/user/7/bus"));
    // Only `yes` says so, and only of a Unix socket.
    for other in ["unix:runtime=no", "unix:runtime=", "tcp:runtime=yes"] {
        assert_eq!(within(other), Err(ErrorCode::Unsupported), "{other}");
    }
    // With no such folder the address is passed over, and says why when
    // no other is left.
    assert_eq!(named("unix:runtime=yes;unix:path=/b"), file("/b"));
    let refused = door("unix:runtime=yes", None).expect_err("no folder");
    assert_eq!(refused.code, ErrorCode::Unsupported);
    let said = &refused.message;
    assert!(said.contains("XDG_RUNTIME_DIR is not set"), "{said}");
}

#[test]
fn a_local_bus_is_taken_by_its_file_or_its_abstract_name() {
    assert_eq!(named("unix:path=/run/user/7/bus"), file("/run/user/7/bus"));
    // As the accessibility bus gives its own, and with the pairs turned.
    let given = "unix:path=/run/user/1000/at-spi/bus_0,guid=0f3c5a";
    assert_eq!(named(given), file("/run/user/1000/at-spi/bus_0"));
    assert_eq!(named("unix:guid=0f3c5a,path=/tmp/bus"), file("/tmp/bus"));
    let abstract_name = Ok(Door::Abstract(b"/tmp/dbus-Xy12".to_vec()));
    assert_eq!(named("unix:abstract=/tmp/dbus-Xy12,guid=0f"), abstract_name);
    // A byte an address may not hold as itself is spelled in hex.
    assert_eq!(named("unix:path=/tmp/a%20b%2cc%3D"), file("/tmp/a b,c="));
    let bytes = Ok(Door::Abstract(vec![0xff, b'a']));
    assert_eq!(named("unix:abstract=%ffa"), bytes);
}

#[test]
fn of_several_addresses_the_first_local_one_is_taken() {
    assert_eq!(named("unix:path=/a;unix:path=/b"), file("/a"));
    assert_eq!(named("tcp:host=localhost,port=1;unix:path=/b"), file("/b"));
    assert_eq!(named("nonsense;;unix:path=/b;"), file("/b"));
}

#[test]
fn anything_else_is_refused_and_says_why() {
    for other in [
        "",
        "tcp:host=127.0.0.1,port=4000",
        "tcp:host=localhost,port=4000,family=ipv6",
        "nonce-tcp:host=localhost,port=4000,noncefile=/tmp/nonce",
        "unixexec:path=/bin/true",
        "autolaunch:",
        "launchd:env=DBUS_LAUNCHD_SESSION_BUS_SOCKET",
        // The folders in which a server makes a socket up: no socket's name.
        "unix:dir=/tmp",
        "unix:tmpdir=/tmp",
        // The session's folder, and these tests name none.
        "unix:runtime=yes",
        "unix:",
        "unix:path=",
        // A key that only ends as the key of a socket does is another key.
        "unix:xpath=/tmp/bus",
        "unix:nopath=/tmp/bus,guid=0f",
        "unix:noabstract=/tmp/dbus-Xy12",
        "unix:path",
        "unix:path=/tmp/a%2",
        "unix:path=/tmp/a%zz",
        "path=/tmp/bus",
        "/tmp/bus",
        "UNIX:path=/tmp/bus",
    ] {
        assert_eq!(named(other), Err(ErrorCode::Unsupported), "{other}");
    }
    let refused = door("tcp:host=example.com,port=4000", None).expect_err("a host");
    assert_eq!(
        refused.message,
        "offhand uses local buses only, and the bus address `tcp:host=example.com,port=4000` \
         names no Unix socket of this computer; it opens no network connection"
    );
}
