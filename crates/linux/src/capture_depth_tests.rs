//! Pictures on X servers of another depth than 24 bits, which the test
//! starts itself: `Xvfb`. Ignored by default; `platform_tests` says how to
//! run them.

use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};

use x11rb::connection::Connection;
use x11rb::protocol::xproto::{ConnectionExt as _, CreateWindowAux, WindowClass};

use crate::capture;
use crate::capture_tests::done;
use crate::platform_tests::{PATIENCE, Started};
use crate::x11::Desktop;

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
