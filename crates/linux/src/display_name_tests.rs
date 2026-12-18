use std::path::Path;

use crate::display_name::{Named, Unnamed, parse};

#[test]
fn a_display_of_this_computer_is_read_with_its_screen() {
    let named = |number, screen| Ok(Named { number, screen });
    assert_eq!(parse(":0"), named(0, 0));
    assert_eq!(parse(":7.1"), named(7, 1));
    assert_eq!(parse("unix:99"), named(99, 0));
    assert_eq!(parse("unix:99.2"), named(99, 2));
    assert_eq!(parse(":65535"), named(65535, 0));
}

#[test]
fn its_file_is_the_one_x_servers_listen_at() {
    let named = parse(":7.1").unwrap();
    assert_eq!(named.door(), Path::new("/tmp/.X11-unix/X7"));
}

#[test]
fn a_name_with_a_host_is_not_taken() {
    for display in [
        "localhost:0",
        "127.0.0.1:0",
        "::1:0",
        "[::1]:0",
        "example.com:10.0",
        "tcp/example.com:0",
        "unix/:0",
        "Unix:0",
        " :0",
        "host::0",
        // A host stays a host whatever stands after it.
        "example.com:no",
    ] {
        assert_eq!(parse(display), Err(Unnamed::Host), "{display}");
    }
}

#[test]
fn what_is_not_written_as_a_display_is_unreadable() {
    for display in [
        "no display",
        "0",
        ":",
        ":x",
        ":0.",
        ":.0",
        ":0.x",
        ":+7",
        ":-1",
        ": 7",
        ":7 ",
        ":65536",
        ":0.0.0",
        "/tmp/.X11-unix/X0",
    ] {
        assert_eq!(parse(display), Err(Unnamed::Unreadable), "{display}");
    }
}
