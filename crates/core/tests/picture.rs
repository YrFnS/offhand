//! When a snapshot says too little, and the picture short enough to send.

use offhand_core::error::ErrorCode;
use offhand_core::perception::{Bounds, Capabilities, Picture, Role, Screenshot, Snapshot, base64};
use offhand_core::platform::{Captured, ElementHandle, RawElement};

fn node(role: Role, name: &str) -> RawElement {
    RawElement::new(ElementHandle(0), role, name)
}

/// A window that holds `inside`.
fn window(inside: Vec<RawElement>) -> Snapshot {
    let mut root = node(Role::Window, "Canvas");
    root.children = inside;
    Snapshot::from_tree(root)
}

/// A capture of `width` by `height` pixels that no packing makes smaller:
/// every byte comes from a generator of pseudo-random numbers.
fn noise(width: u32, height: u32) -> Captured {
    let mut state = 0x2545_f491_u32;
    let mut byte = || {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (state >> 24) as u8
    };
    Captured {
        bounds: Bounds {
            x: -40,
            y: 25,
            width,
            height,
        },
        width,
        height,
        rgb: (0..width * height * 3).map(|_| byte()).collect(),
    }
}

#[test]
fn base64_is_what_rfc_4648_writes() {
    for (bytes, text) in [
        ("", ""),
        ("f", "Zg=="),
        ("fo", "Zm8="),
        ("foo", "Zm9v"),
        ("foob", "Zm9vYg=="),
        ("fooba", "Zm9vYmE="),
        ("foobar", "Zm9vYmFy"),
    ] {
        assert_eq!(base64(bytes.as_bytes()), text);
    }
    // The two characters that are neither a letter nor a digit.
    assert_eq!(base64(&[0xfb, 0xff]), "+/8=");
    assert_eq!(base64(&[0x00, 0x10, 0x83, 0xff]), "ABCD/w==");
}

#[test]
fn usable_counts_what_a_caller_could_act_on_or_read() {
    let press = Capabilities {
        press: true,
        ..Capabilities::default()
    };
    // A pane with no name that takes no command, and a blank name.
    let pane = node(Role::Group, "");
    let blank = node(Role::Text, " \t");
    // Read by its name, read by its value, and acted on with no name.
    let label = node(Role::Text, "Level 3");
    let mut bar = node(Role::Other, "");
    bar.value = Some("Canvas".to_owned());
    let mut icon = node(Role::Button, "");
    icon.capabilities = press;
    // Inside the pane, and so counted as deep as it sits.
    let mut holder = node(Role::Group, "");
    holder.children = vec![node(Role::Link, "Help")];

    assert_eq!(window(vec![]).usable(), 0, "the window is not counted");
    assert_eq!(window(vec![pane, blank]).usable(), 0);
    assert_eq!(window(vec![label, bar, icon, holder]).usable(), 4);
}

#[test]
fn a_password_field_counts_though_its_value_is_never_read() {
    let mut secret = node(Role::TextField, "");
    secret.state.password = true;
    secret.value = Some("hunter2".to_owned());
    assert_eq!(window(vec![secret.clone()]).usable(), 0);
    secret.capabilities.set_value = true;
    assert_eq!(window(vec![secret]).usable(), 1);
}

#[test]
fn too_little_is_fewer_than_the_setting_and_never_with_zero() {
    let three = window(vec![
        node(Role::Text, "a"),
        node(Role::Text, "b"),
        node(Role::Text, "c"),
    ]);
    assert!(three.says_too_little(4));
    assert!(!three.says_too_little(3));
    assert!(!three.says_too_little(0));
    assert!(!window(vec![]).says_too_little(0));
    assert!(window(vec![]).says_too_little(1));
}

#[test]
fn a_picture_that_fits_is_the_screenshot_at_the_size_cap() {
    let captured = noise(40, 30);
    let whole = Picture::fitting(&captured, 1568, 1 << 20, &[]).unwrap();
    assert_eq!(whole.shot, Screenshot::new(captured.clone(), 1568).unwrap());
    assert_eq!(whole.base64, base64(&whole.shot.to_png()));
    assert!(!whole.shot.scaled_down());

    // The cap comes first, and the room exactly as long as the text fits.
    let capped = Picture::fitting(&captured, 20, whole.base64.len(), &[]).unwrap();
    assert_eq!((capped.shot.width, capped.shot.height), (20, 15));
    let exact = Picture::fitting(&captured, 1568, whole.base64.len(), &[]).unwrap();
    assert_eq!(exact, whole);
}

#[test]
fn a_picture_too_long_is_made_smaller_until_it_fits() {
    let captured = noise(256, 192);
    let whole = Picture::fitting(&captured, 1568, 1 << 20, &[]).unwrap();
    let room = whole.base64.len() * 2 / 5;

    let small = Picture::fitting(&captured, 1568, room, &[]).unwrap();
    assert!(small.base64.len() <= room, "{}", small.base64.len());
    assert_eq!(small.base64, base64(&small.shot.to_png()));
    // Three quarters of each side, twice: the first is still too long.
    assert_eq!((small.shot.width, small.shot.height), (144, 108));
    // It still shows the same place, so its pixels map to the same points.
    assert!(small.shot.scaled_down());
    assert_eq!(small.shot.captured, (256, 192));
    assert_eq!(small.shot.bounds, captured.bounds);
    assert_eq!(small.shot.point(0, 0), Some((-40, 25)));
    assert_eq!(small.shot.point(143, 107), Some((215, 216)));
}

#[test]
fn a_picture_that_never_fits_is_given_up_after_a_bounded_number_of_steps() {
    // Eight steps of three quarters leave 24 of 256 pixels, and no fewer.
    let error = Picture::fitting(&noise(256, 192), 1568, 16, &[]).unwrap_err();
    assert_eq!(error.code, ErrorCode::Io);
    assert!(
        error.message.starts_with("a picture of 24x18 pixels is "),
        "{error}"
    );
    assert!(error.message.ends_with("room for 16"), "{error}");
    // One pixel cannot be made smaller.
    let error = Picture::fitting(&noise(1, 1), 1568, 0, &[]).unwrap_err();
    assert!(
        error.message.starts_with("a picture of 1x1 pixels"),
        "{error}"
    );
}

#[test]
fn the_least_room_a_picture_needs_is_that_of_one_black_pixel() {
    let least = Picture::least();
    let mut black = noise(1, 1);
    black.rgb = vec![0; 3];
    let fitted = Picture::fitting(&black, 1568, least, &[]).unwrap();
    assert_eq!(fitted.base64.len(), least);
    assert!(Picture::fitting(&black, 1568, least - 1, &[]).is_err());
    // No other pixel packs smaller, and nor do more pixels.
    for other in [noise(1, 1), noise(2, 1)] {
        let fitted = Picture::fitting(&other, 1568, 1 << 20, &[]).unwrap();
        assert!(fitted.base64.len() >= least, "{}", fitted.base64.len());
    }
}

#[test]
fn a_capture_whose_pixels_do_not_fit_its_size_is_no_picture() {
    let mut short = noise(4, 3);
    short.rgb.pop();
    let error = Picture::fitting(&short, 1568, 1 << 20, &[]).unwrap_err();
    assert_eq!(error.code, ErrorCode::Io);
}
