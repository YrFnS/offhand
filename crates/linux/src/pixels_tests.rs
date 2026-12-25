use offhand_core::error::ErrorCode;
use x11rb::protocol::xproto::{Depth, Format, ImageOrder, Screen, Setup, Visualtype};

use crate::pixels::{Layout, PIXELS_MOST, fits};

/// The bits of red, green and blue as nearly every X server has them.
const RGB: [u32; 3] = [0xff_0000, 0xff00, 0xff];
/// The same with blue in the highest byte.
const BGR: [u32; 3] = [0xff, 0xff00, 0xff_0000];
const LOW_FIRST: bool = false;
const HIGH_FIRST: bool = true;

/// Two pixels, red 1 green 2 blue 3 and red 40 green 50 blue 60.
const TWO: [u8; 6] = [1, 2, 3, 40, 50, 60];

#[test]
fn four_bytes_a_pixel_are_read_in_either_byte_order() {
    let low = Layout::new(24, 32, 32, LOW_FIRST, RGB).unwrap();
    // Blue, green, red and a byte that holds nothing.
    let pixels = [3, 2, 1, 0, 60, 50, 40, 0];
    assert_eq!(low.rgb(&pixels, 2, 1).unwrap(), TWO);
    let high = Layout::new(24, 32, 32, HIGH_FIRST, RGB).unwrap();
    let pixels = [0, 1, 2, 3, 0, 40, 50, 60];
    assert_eq!(high.rgb(&pixels, 2, 1).unwrap(), TWO);
    // Two rows of one pixel are the same bytes.
    assert_eq!(high.rgb(&pixels, 1, 2).unwrap(), TWO);
}

#[test]
fn a_visual_that_keeps_blue_highest_is_read_by_its_masks() {
    let low = Layout::new(24, 32, 32, LOW_FIRST, BGR).unwrap();
    assert_eq!(low.rgb(&[1, 2, 3, 0, 40, 50, 60, 0], 2, 1).unwrap(), TWO);
    let high = Layout::new(24, 32, 32, HIGH_FIRST, BGR).unwrap();
    assert_eq!(high.rgb(&[0, 3, 2, 1, 0, 60, 50, 40], 2, 1).unwrap(), TWO);
}

#[test]
fn the_alpha_of_a_32_bit_visual_is_left_out() {
    let layout = Layout::new(32, 32, 32, LOW_FIRST, RGB).unwrap();
    // The same two colours, see-through and solid: three bytes a pixel
    // come out either way, and no fourth.
    for alpha in [0, 128, 255] {
        let pixels = [3, 2, 1, alpha, 60, 50, 40, alpha];
        assert_eq!(layout.rgb(&pixels, 2, 1).unwrap(), TWO, "alpha {alpha}");
    }
    let high = Layout::new(32, 32, 32, HIGH_FIRST, RGB).unwrap();
    assert_eq!(high.rgb(&[0, 1, 2, 3, 255, 40, 50, 60], 2, 1).unwrap(), TWO);
}

#[test]
fn three_bytes_a_pixel_are_read_in_either_byte_order() {
    let low = Layout::new(24, 24, 8, LOW_FIRST, RGB).unwrap();
    assert_eq!(low.rgb(&[3, 2, 1, 60, 50, 40], 2, 1).unwrap(), TWO);
    let high = Layout::new(24, 24, 8, HIGH_FIRST, RGB).unwrap();
    assert_eq!(high.rgb(&[1, 2, 3, 40, 50, 60], 2, 1).unwrap(), TWO);
}

#[test]
fn what_fills_a_row_up_is_left_out() {
    // One pixel of three bytes in rows of 32 bits: a byte fills each up.
    let layout = Layout::new(24, 24, 32, LOW_FIRST, RGB).unwrap();
    let filled = [3, 2, 1, 99, 60, 50, 40, 99];
    assert_eq!(layout.rgb(&filled, 1, 2).unwrap(), TWO);
    // Three pixels are nine bytes, in rows of twelve.
    let rows = [3, 2, 1, 6, 5, 4, 9, 8, 7, 99, 99, 99];
    let three = layout.rgb(&rows, 3, 1).unwrap();
    assert_eq!(three, [1, 2, 3, 4, 5, 6, 7, 8, 9]);
    // Rows of 16 bits: one pixel is filled up to four bytes, and two
    // pixels, six bytes, need nothing.
    let layout = Layout::new(24, 24, 16, LOW_FIRST, RGB).unwrap();
    assert_eq!(layout.rgb(&filled, 1, 2).unwrap(), TWO);
    assert_eq!(layout.rgb(&[3, 2, 1, 60, 50, 40], 2, 1).unwrap(), TWO);
    // What the server sends after the last row is left out too.
    let layout = Layout::new(24, 32, 32, LOW_FIRST, RGB).unwrap();
    let pixels = [3, 2, 1, 0, 60, 50, 40, 0, 7, 7, 7, 7];
    assert_eq!(layout.rgb(&pixels, 2, 1).unwrap(), TWO);
}

#[test]
fn fewer_bytes_than_the_size_needs_are_an_error() {
    let layout = Layout::new(24, 32, 32, LOW_FIRST, RGB).unwrap();
    let short = layout.rgb(&[3, 2, 1, 0, 60, 50, 40], 2, 1).unwrap_err();
    assert_eq!(short.code, ErrorCode::Io);
    let said = "the X server sent 7 bytes for a picture of 2x1 pixels";
    assert_eq!(short.message, said);
    assert_eq!(layout.rgb(&[], 0, 0).unwrap_err().code, ErrorCode::Io);
}

#[test]
fn colours_of_fewer_or_more_bits_than_eight_are_brought_to_eight() {
    // 16 bits: five of red, six of green, five of blue. The brightest of
    // each, none, and one of the middle: 16 of 31 is 131.6, 32 of 63 129.5.
    let masks = [0xf800, 0x07e0, 0x001f];
    let low = Layout::new(16, 16, 32, LOW_FIRST, masks).unwrap();
    let high = Layout::new(16, 16, 32, HIGH_FIRST, masks).unwrap();
    for (pixel, rgb) in [
        (0xffff_u16, [255, 255, 255]),
        (0, [0, 0, 0]),
        (0xf800, [255, 0, 0]),
        (0x07e0, [0, 255, 0]),
        (0x001f, [0, 0, 255]),
        (16 << 11 | 32 << 5 | 1, [132, 130, 8]),
    ] {
        // One pixel, filled up to a row of 32 bits.
        let row = |[one, two]: [u8; 2]| [one, two, 99, 99];
        let read = low.rgb(&row(pixel.to_le_bytes()), 1, 1).unwrap();
        assert_eq!(read, rgb, "{pixel:#x}");
        let read = high.rgb(&row(pixel.to_be_bytes()), 1, 1).unwrap();
        assert_eq!(read, rgb, "{pixel:#x}");
    }
    // 30 bits: ten of each. 512 of 1023 is 127.6.
    let masks = [0x3ff0_0000, 0x000f_fc00, 0x0000_03ff];
    let layout = Layout::new(30, 32, 32, LOW_FIRST, masks).unwrap();
    let pixels = [1023_u32 << 20 | 512 << 10, 1023, 4 << 20 | 2 << 10 | 1];
    let bytes: Vec<u8> = pixels.iter().flat_map(|one| one.to_le_bytes()).collect();
    let read = layout.rgb(&bytes, 3, 1).unwrap();
    assert_eq!(read, [255, 128, 0, 0, 0, 255, 1, 0, 0]);
    // 8 bits: three, three and two, with no table.
    let layout = Layout::new(8, 8, 32, LOW_FIRST, [0x07, 0x38, 0xc0]).unwrap();
    let read = layout.rgb(&[0xff, 0x07, 0xc0, 0x38], 4, 1).unwrap();
    assert_eq!(read, [255, 255, 255, 255, 0, 0, 0, 0, 255, 0, 255, 0]);
}

#[test]
fn a_layout_that_is_not_converted_is_refused_by_its_depth() {
    let refused = [
        // 8 bits: a number of a colour table.
        (8, 8, [0, 0, 0]),
        // A pixel too narrow for its three bytes.
        (24, 16, RGB),
        // Two pixels in a byte.
        (4, 4, [0x8, 0x6, 0x1]),
        // Bits of one colour that are apart, and more of it than any has.
        (24, 32, [0xf0f0_0000, 0xff00, 0xff]),
        (24, 32, [0xffff_f000, 0xf00, 0xff]),
    ];
    for (depth, bits, masks) in refused {
        let error = Layout::new(depth, bits, 32, LOW_FIRST, masks).unwrap_err();
        assert_eq!(error.code, ErrorCode::Unsupported, "{depth}");
        let named = format!("keeps this one in {depth} bits ({bits} bits a pixel");
        assert!(error.message.contains(&named), "{}", error.message);
    }
    // Rows filled up to no whole byte.
    for pad in [0, 1, 12] {
        let error = Layout::new(24, 32, pad, LOW_FIRST, RGB).unwrap_err();
        assert_eq!(error.code, ErrorCode::Unsupported, "{pad}");
    }
}

/// What a server says of itself: one screen with a visual of 24 bits and
/// one of 32, both in 32 bits a pixel.
fn setup(order: ImageOrder) -> Setup {
    let visual = |visual_id, [red_mask, green_mask, blue_mask]: [u32; 3]| Visualtype {
        visual_id,
        red_mask,
        green_mask,
        blue_mask,
        ..Visualtype::default()
    };
    let depth = |depth, visuals| Depth { depth, visuals };
    let format = |depth, bits_per_pixel| Format {
        depth,
        bits_per_pixel,
        scanline_pad: 32,
    };
    Setup {
        image_byte_order: order,
        pixmap_formats: vec![format(1, 1), format(24, 32), format(32, 32)],
        roots: vec![Screen {
            allowed_depths: vec![
                depth(24, vec![visual(0x21, RGB), visual(0x22, BGR)]),
                depth(32, vec![visual(0x40, RGB)]),
                depth(16, Vec::new()),
            ],
            ..Screen::default()
        }],
        ..Setup::default()
    }
}

#[test]
fn the_layout_is_what_the_server_said_of_the_depth_and_the_visual() {
    let low = setup(ImageOrder::LSB_FIRST);
    let rgb = Layout::new(24, 32, 32, LOW_FIRST, RGB).unwrap();
    assert_eq!(Layout::of(&low, 24, 0x21).unwrap(), rgb);
    let bgr = Layout::new(24, 32, 32, LOW_FIRST, BGR).unwrap();
    assert_eq!(Layout::of(&low, 24, 0x22).unwrap(), bgr);
    let deep = Layout::new(32, 32, 32, LOW_FIRST, RGB).unwrap();
    assert_eq!(Layout::of(&low, 32, 0x40).unwrap(), deep);
    let high = setup(ImageOrder::MSB_FIRST);
    let rgb = Layout::new(24, 32, 32, HIGH_FIRST, RGB).unwrap();
    assert_eq!(Layout::of(&high, 24, 0x21).unwrap(), rgb);
    assert_ne!(Layout::of(&high, 24, 0x21), Layout::of(&low, 24, 0x21));

    // A visual the server did not list, and a depth it gave no layout for.
    for (depth, visual) in [(24, 0x99), (16, 0x21), (1, 0x21)] {
        let error = Layout::of(&low, depth, visual).unwrap_err();
        assert_eq!(error.code, ErrorCode::Unsupported, "{depth} {visual}");
        let named = format!("keeps this one in {depth} bits");
        assert!(error.message.contains(&named), "{}", error.message);
    }
}

#[test]
fn a_picture_over_the_bound_is_refused_before_it_is_asked_for() {
    // The largest display sold, and two of them side by side.
    assert!(fits(7680, 4320).is_ok());
    assert!(fits(15360, 4320).is_ok());
    assert!(fits(8192, 8192).is_ok());
    assert_eq!(u64::from(8192_u32) * 8192, PIXELS_MOST);
    assert!(fits(0, 0).is_ok());
    for (width, height) in [(8193, 8192), (65_535, 65_535), (u32::MAX, u32::MAX)] {
        let error = fits(width, height).unwrap_err();
        assert_eq!(error.code, ErrorCode::Unsupported);
        let said = format!(
            "a picture of {width}x{height} pixels is larger than offhand takes: 67108864 pixels \
             at most"
        );
        assert_eq!(error.message, said);
    }
}
