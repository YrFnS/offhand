//! Pictures on X servers of another depth than 24 bits, and on one with
//! `Xft.dpi` set, which the test starts itself: `Xvfb`. Ignored by default;
//! `platform_tests` says how to run them.

use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};

use offhand_core::perception::Bounds;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    AtomEnum, ConnectionExt as _, CreateWindowAux, PropMode, WindowClass,
};
use x11rb::wrapper::ConnectionExt as _;

use crate::capture_own_tests::made;
use crate::capture_tests::{GREEN, colours, done};
use crate::platform_tests::{PATIENCE, Started};
use crate::x11::Desktop;
use crate::{capture, display_list};

/// An X server with one screen of `depth` bits, and the display it chose.
fn server(depth: u8) -> (Started, String) {
    let screen = format!("200x100x{depth}");
    let started = Command::new("Xvfb")
        .args(["-displayfd", "1", "-screen", "0", &screen])
        .args(["-nolisten", "tcp"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn();
    let mut started = Started(started.expect("Xvfb starts"));
    let said = started.0.stdout.take().expect("its output");
    let mut number = String::new();
    let read = BufReader::new(said).read_line(&mut number);
    read.expect("it says which display it is");
    let display = format!(":{}", number.trim());
    (started, display)
}

#[test]
#[ignore = "starts virtual X servers of its own"]
fn a_window_and_a_display_of_30_16_and_24_bits_are_captured_in_their_colours() {
    for depth in [30, 16, 24] {
        let (_server, display) = server(depth);
        let open = || Desktop::connect_to(Some(&display), false, PATIENCE);
        let (own, desktop) = (open().expect("the server"), open().expect("the server"));
        let conn = own.conn();
        let colours = conn.setup().roots[0].default_colormap;
        // An odd width, so that a row is filled up.
        let (width, height) = (31, 20);
        for asked in [
            [0x12_u16, 0xc4, 0x56],
            [0xff, 0, 0],
            [0, 0, 0xff],
            [0xff; 3],
        ] {
            // The server says which pixel comes nearest to the colour, and
            // what that one shows.
            let [red, green, blue] = asked.map(|colour| colour * 0x101);
            let given = conn.alloc_color(colours, red, green, blue);
            let given = given.expect("a request").reply().expect("a colour");
            let shown = [given.red, given.green, given.blue].map(|colour| colour >> 8);
            let window = conn.generate_id().expect("an id");
            let look = CreateWindowAux::new().background_pixel(given.pixel);
            let class = WindowClass::INPUT_OUTPUT;
            done(conn.create_window(0, window, own.root, 9, 7, width, height, 0, class, 0, &look));
            done(conn.map_window(window));
            let picture = capture::window(&desktop, window);
            let picture = picture.unwrap_or_else(|error| panic!("{depth} bits: {error:?}"));
            assert_eq!((picture.width, picture.height), (31, 20));
            let near = |pixel: &[u8; 3]| {
                let each = pixel.iter().zip(shown);
                let mut apart = each.map(|(&got, shown)| u16::from(got).abs_diff(shown));
                apart.all(|apart| apart <= 1)
            };
            let pixels = picture.rgb.as_chunks::<3>().0;
            assert_eq!(pixels.len(), 31 * 20);
            assert!(
                pixels.iter().all(near),
                "{depth} bits, {shown:?}: {pixels:?}"
            );
            // The same on the screen, at the window's place.
            let screen = capture::display(&desktop, 1).expect("the display");
            let corner = (7 * screen.width as usize + 9) * 3;
            let [at, ..] = screen.rgb[corner..].as_chunks::<3>().0 else {
                panic!("the screen is larger than that");
            };
            assert!(near(at), "{depth} bits, {shown:?}: {at:?}");
            done(conn.destroy_window(window));
        }
        println!("RAN: a window and the display on a screen of {depth} bits in their colours");
    }
}

#[test]
#[ignore = "starts a virtual X server of its own and sets its Xft.dpi"]
fn with_xft_dpi_set_a_window_and_the_display_are_captured_at_their_own_pixels() {
    let (_server, display) = server(24);
    let open = || Desktop::connect_to(Some(&display), false, PATIENCE);
    let (own, desktop) = (open().expect("the server"), open().expect("the server"));
    let conn = own.conn();
    let scale = || display_list::list(&desktop).expect("the displays")[0].scale_percent;
    assert_eq!(scale(), 100, "a new server sets no Xft.dpi");
    // What `xrdb -merge` does: the resources are a text on the root window.
    let (resources, text) = (AtomEnum::RESOURCE_MANAGER, AtomEnum::STRING);
    let twice = b"Xft.dpi:\t192\n";
    done(conn.change_property8(PropMode::REPLACE, own.root, resources, text, twice));
    assert_eq!(scale(), 200);

    // An odd width, at a place that is no multiple of the scale.
    let place = Bounds {
        x: 9,
        y: 7,
        width: 31,
        height: 20,
    };
    let window = made(&own, own.root, place, 0, false).expect("a window");
    done(conn.map_window(window));
    let all = 31 * 20;
    let picture = capture::window(&desktop, window).expect("the window");
    assert_eq!(picture.bounds, place);
    assert_eq!((picture.width, picture.height), (31, 20));
    assert_eq!(colours(&picture).get(&GREEN), Some(&all));
    // The screen is the 200x100 the server was started with, and the window
    // is on it where it was put, at its own size.
    let screen = capture::display(&desktop, 1).expect("the display");
    assert_eq!((screen.width, screen.height), (200, 100));
    assert_eq!(colours(&screen).get(&GREEN), Some(&all));
    let pixel = |x: usize, y: usize| screen.rgb[(y * 200 + x) * 3..][..3].to_owned();
    assert_eq!(
        (pixel(9, 7), pixel(39, 26)),
        (GREEN.to_vec(), GREEN.to_vec())
    );
    assert!(pixel(8, 7) != GREEN && pixel(40, 26) != GREEN);
    println!(
        "RAN: with Xft.dpi 192 the display is listed at 200% and is captured at 200x100, and \
         a window of 31x20 at 9,7 is captured there at 31x20, every pixel its own"
    );
}
