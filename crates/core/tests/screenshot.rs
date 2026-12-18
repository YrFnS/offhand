//! A screenshot's size cap, the mapping from its pixels to the screen, its
//! PNG bytes, its setting, and the fake platform's captures.

use offhand_core::config::Config;
use offhand_core::error::ErrorCode;
use offhand_core::perception::{Bounds, Role, Screenshot};
use offhand_core::platform::fake::FakePlatform;
use offhand_core::platform::{
    CaptureTarget, Captured, ElementHandle, Platform, RawElement, Window, WindowHandle,
};

fn bounds(x: i32, y: i32, width: u32, height: u32) -> Bounds {
    Bounds {
        x,
        y,
        width,
        height,
    }
}

/// A capture of `width` by `height` pixels that shows `bounds`. Each pixel
/// is its own colour: red counts the column, green the row.
fn captured(bounds: Bounds, width: u32, height: u32) -> Captured {
    let pixel = |at: u32| [(at % width) as u8, (at / width) as u8, 7];
    Captured {
        bounds,
        width,
        height,
        rgb: (0..width * height).flat_map(pixel).collect(),
    }
}

/// The size and the pixels a PNG file of ours holds: the signature, then
/// the three chunks `IHDR`, `IDAT` and `IEND`, each as long as it says.
fn decoded(file: &[u8]) -> (u32, u32, Vec<u8>) {
    let number = |bytes: &[u8]| u32::from_be_bytes(bytes.try_into().expect("four bytes"));
    assert_eq!(file[..8], *b"\x89PNG\r\n\x1a\n");
    let mut chunks = Vec::new();
    let mut rest = &file[8..];
    while !rest.is_empty() {
        let length = number(&rest[..4]) as usize;
        chunks.push((&rest[4..8], &rest[8..8 + length]));
        rest = &rest[12 + length..];
    }
    let [(b"IHDR", header), (b"IDAT", packed), (b"IEND", [])] = chunks[..] else {
        panic!("the chunks of a PNG file, in order: {chunks:?}");
    };
    // Eight bits a sample, truecolour, not interlaced.
    assert_eq!(header[8..], [8, 2, 0, 0, 0]);
    let (width, height) = (number(&header[..4]), number(&header[4..8]));
    let rows = miniz_oxide::inflate::decompress_to_vec_zlib(packed).expect("a zlib stream");
    assert_eq!(rows.len(), (width as usize * 3 + 1) * height as usize);
    let mut pixels = Vec::new();
    for row in rows.chunks_exact(width as usize * 3 + 1) {
        assert_eq!(row[0], 0, "each row is written unfiltered");
        pixels.extend(&row[1..]);
    }
    (width, height, pixels)
}

#[test]
fn a_capture_within_the_cap_is_kept_as_it_is() {
    let capture = captured(bounds(10, 20, 4, 3), 4, 3);
    for side in [4, 5, u32::MAX] {
        let shot = Screenshot::new(capture.clone(), side).unwrap();
        assert_eq!((shot.width, shot.height), (4, 3), "{side}");
        assert_eq!(shot.captured, (4, 3));
        assert!(!shot.scaled_down());
        assert_eq!(shot.scale(), (1.0, 1.0));
        assert_eq!(shot.bounds, bounds(10, 20, 4, 3));
        assert_eq!(decoded(&shot.to_png()), (4, 3, capture.rgb.clone()));
    }
}

#[test]
fn a_larger_capture_is_scaled_down_to_the_cap_and_says_so() {
    let shot = Screenshot::new(captured(bounds(0, 0, 4, 2), 4, 2), 2).unwrap();
    assert_eq!((shot.width, shot.height), (2, 1));
    assert_eq!(shot.captured, (4, 2));
    assert!(shot.scaled_down());
    assert_eq!(shot.scale(), (2.0, 2.0));
    // What it shows of the screen is what was captured.
    assert_eq!(shot.bounds, bounds(0, 0, 4, 2));
    // Each pixel is the average of the two-by-two block it covers: columns
    // 0 and 1, then 2 and 3, of rows 0 and 1.
    let (width, height, pixels) = decoded(&shot.to_png());
    assert_eq!((width, height), (2, 1));
    assert_eq!(pixels, [0, 0, 7, 2, 0, 7]);
}

#[test]
fn the_cap_is_on_the_longer_side_and_keeps_the_shape() {
    let size = |width: u32, height: u32, side: u32| {
        let shot = Screenshot::new(captured(bounds(0, 0, width, height), width, height), side);
        let shot = shot.unwrap();
        (shot.width, shot.height)
    };
    assert_eq!(size(192, 108, 96), (96, 54));
    assert_eq!(size(108, 192, 96), (54, 96));
    assert_eq!(size(100, 100, 30), (30, 30));
    // 75 * 100 / 200 is 37.5, which rounds up.
    assert_eq!(size(200, 75, 100), (100, 38));
    // No side goes below one pixel.
    assert_eq!(size(200, 1, 50), (50, 1));
    assert_eq!(size(3, 200, 1), (1, 1));
}

#[test]
fn a_pixel_maps_to_the_screen_point_in_its_middle() {
    // A window on a display left of the main one, one pixel to a point.
    let plain = Screenshot::new(captured(bounds(-1280, 40, 8, 6), 8, 6), 100).unwrap();
    assert_eq!(plain.point(0, 0), Some((-1280, 40)));
    assert_eq!(plain.point(7, 5), Some((-1273, 45)));
    assert_eq!(plain.point(8, 0), None);
    assert_eq!(plain.point(0, 6), None);

    // Scaled down to half: each pixel covers two points each way.
    let half = Screenshot::new(captured(bounds(-1280, 40, 8, 6), 8, 6), 4).unwrap();
    assert_eq!((half.width, half.height), (4, 3));
    assert_eq!(half.point(0, 0), Some((-1279, 41)));
    assert_eq!(half.point(3, 2), Some((-1273, 45)));
    assert_eq!(half.point(4, 0), None);

    // A display that packs two pixels into a point, DPI aware: the picture
    // is twice the size of the place it shows.
    let dense = Screenshot::new(captured(bounds(100, 200, 4, 3), 8, 6), 100).unwrap();
    assert!(!dense.scaled_down());
    assert_eq!(dense.scale(), (0.5, 0.5));
    assert_eq!(dense.point(0, 0), Some((100, 200)));
    assert_eq!(dense.point(1, 1), Some((100, 200)));
    assert_eq!(dense.point(7, 5), Some((103, 202)));
}

#[test]
fn the_png_file_carries_the_checksums_a_reader_checks() {
    let file = Screenshot::new(captured(bounds(0, 0, 1, 1), 1, 1), 1)
        .unwrap()
        .to_png();
    // The header of a one-by-one truecolour picture and the end of every
    // PNG file are the same bytes in any file, checksum included.
    let header = [
        0, 0, 0, 13, b'I', b'H', b'D', b'R', 0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0, 0, 0, 0x90, 0x77,
        0x53, 0xde,
    ];
    assert_eq!(file[8..33], header);
    let end = [0, 0, 0, 0, b'I', b'E', b'N', b'D', 0xae, 0x42, 0x60, 0x82];
    assert_eq!(file[file.len() - 12..], end);
}

#[test]
fn a_capture_whose_pixels_do_not_fit_its_size_is_refused() {
    let mut short = captured(bounds(0, 0, 4, 3), 4, 3);
    short.rgb.pop();
    let nothing = captured(bounds(0, 0, 4, 3), 0, 3);
    let nowhere = captured(bounds(0, 0, 0, 3), 4, 3);
    for capture in [short, nothing, nowhere] {
        let error = Screenshot::new(capture, 100).unwrap_err();
        assert_eq!(error.code, ErrorCode::Io);
    }
}

#[test]
fn the_size_cap_is_a_setting_with_a_default_in_the_golden_file() {
    assert_eq!(Config::default().screenshot.side_pixels, 1568);
    let golden = include_str!("golden/defaults.toml");
    let named = golden.parse::<toml::Table>().unwrap();
    // The golden file names every key of the section.
    assert_eq!(
        named["screenshot"].as_table().map(toml::Table::len),
        Some(2)
    );
    assert_eq!(named["screenshot"]["side_pixels"].as_integer(), Some(1568));

    let config = Config::from_toml("[screenshot]\nside_pixels = 800").unwrap();
    assert_eq!(config.screenshot.side_pixels, 800);
    let error = Config::from_toml("[screenshot]\nside_pixels = 0").unwrap_err();
    assert_eq!(error.code, ErrorCode::InvalidConfig);
    assert_eq!(error.message, "screenshot.side_pixels must be at least 1");
    let typo = Config::from_toml("[screenshot]\nside_pixel = 800").unwrap_err();
    assert_eq!(typo.code, ErrorCode::InvalidConfig);
}

#[test]
fn how_few_is_a_setting_with_a_default_in_the_golden_file() {
    assert_eq!(Config::default().screenshot.few_elements, 10);
    let golden = include_str!("golden/defaults.toml");
    let named = golden.parse::<toml::Table>().unwrap();
    assert_eq!(named["screenshot"]["few_elements"].as_integer(), Some(10));

    let config = Config::from_toml("[screenshot]\nfew_elements = 0").unwrap();
    assert_eq!(config.screenshot.few_elements, 0);
    assert_eq!(config.screenshot.side_pixels, 1568);
    let typo = Config::from_toml("[screenshot]\nfew_element = 3").unwrap_err();
    assert_eq!(typo.code, ErrorCode::InvalidConfig);
    let negative = Config::from_toml("[screenshot]\nfew_elements = -1").unwrap_err();
    assert_eq!(negative.code, ErrorCode::InvalidConfig);
}

#[test]
fn the_fake_platform_gives_the_picture_scripted_for_a_target() {
    let mut platform = FakePlatform::new();
    let window = Window {
        handle: WindowHandle(7),
        app: "notes".to_owned(),
        title: "Notes".to_owned(),
        bounds: bounds(0, 0, 4, 3),
        focused: true,
    };
    let tree = RawElement::new(ElementHandle(1), Role::Window, "Notes");
    platform.set_window(window, tree);
    let (of_window, of_display) = (
        CaptureTarget::Window(WindowHandle(7)),
        CaptureTarget::Display(1),
    );

    // A window with no picture, as a minimised one; no such window; no
    // such display.
    let code = |platform: &mut FakePlatform, target| platform.capture(target).unwrap_err().code;
    assert_eq!(code(&mut platform, of_window), ErrorCode::Unsupported);
    let absent = CaptureTarget::Window(WindowHandle(8));
    assert_eq!(code(&mut platform, absent), ErrorCode::StaleRef);
    assert_eq!(code(&mut platform, of_display), ErrorCode::StaleRef);

    let (small, large) = (
        captured(bounds(0, 0, 4, 3), 4, 3),
        captured(bounds(0, 0, 8, 6), 8, 6),
    );
    platform.set_picture(of_window, small.clone());
    platform.set_picture(of_display, large.clone());
    assert_eq!(platform.capture(of_window), Ok(small));
    assert_eq!(platform.capture(of_display), Ok(large.clone()));
    // A picture scripted again replaces the first.
    platform.set_picture(of_window, large.clone());
    assert_eq!(platform.capture(of_window), Ok(large));
    // A capture is a read: nothing was acted on.
    assert!(platform.received().is_empty());
}
