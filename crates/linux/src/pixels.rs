//! The pixels of an X image as core wants them: red, green and blue, a byte
//! each, row by row with no gap. Nothing here asks the server.
//!
//! The server says how it lays an image out when the connection opens: the
//! bits a pixel takes and the bits a row is padded to, for each depth, the
//! order of a pixel's bytes, and for each visual which bits of a pixel hold
//! red, green and blue. Converted are the layouts whose colours are a byte
//! each: 24 or 32 bits of depth, in 32 or 24 bits a pixel, either byte
//! order, any padding. Every other is refused by its depth. What a 32-bit
//! visual holds beside the colours, its alpha, is never read, so no picture
//! comes out transparent.

use offhand_core::error::{Error, ErrorCode};
use x11rb::protocol::xproto::{ImageOrder, Setup, Visualid};

/// The most pixels one picture may hold: 64 million, twice a display of
/// 7680x4320, the largest sold. The server's reply is then 256 MiB at
/// most, at four bytes a pixel, and the picture made of it three quarters
/// of that. The protocol itself would let a window of 65,535 pixels a side
/// answer with 16 GiB.
pub(crate) const PIXELS_MOST: u64 = 64 * 1024 * 1024;

/// Fails for a picture of more than `PIXELS_MOST` pixels, which is asked
/// before the server is: its reply would be as large as the size says.
pub(crate) fn fits(width: u32, height: u32) -> Result<(), Error> {
    if u64::from(width) * u64::from(height) <= PIXELS_MOST {
        return Ok(());
    }
    Err(Error::new(
        ErrorCode::Unsupported,
        format!(
            "a picture of {width}x{height} pixels is larger than offhand takes: \
             {PIXELS_MOST} pixels at most"
        ),
    ))
}

/// How the server lays out the pixels of one image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Layout {
    /// How many bytes a pixel takes: 4 or 3.
    bytes: usize,
    /// How many bits a row is filled up to a multiple of.
    pad: usize,
    /// Which of a pixel's bytes hold red, green and blue.
    colours: [usize; 3],
}

impl Layout {
    /// The layout of an image of `depth` bits of colour, in `bits` bits a
    /// pixel and rows padded to `pad` bits, whose visual keeps red, green
    /// and blue in the bits `masks` name. `msb_first` says that a pixel's
    /// highest byte comes first.
    pub(crate) fn new(
        depth: u8,
        bits: u8,
        pad: u8,
        msb_first: bool,
        masks: [u32; 3],
    ) -> Result<Self, Error> {
        let bytes = usize::from(bits / 8);
        // The byte of a pixel that a colour fills, counted from the lowest.
        let byte = |mask: u32| (0..bytes).find(|&byte| mask == 0xff << (byte * 8));
        let [Some(red), Some(green), Some(blue)] = masks.map(byte) else {
            return Err(unread(depth, bits, masks));
        };
        let known = matches!(depth, 24 | 32) && matches!(bits, 24 | 32) && pad.is_multiple_of(8);
        if !known || pad == 0 {
            return Err(unread(depth, bits, masks));
        }
        let place = |byte: usize| if msb_first { bytes - 1 - byte } else { byte };
        Ok(Self {
            bytes,
            pad: usize::from(pad),
            colours: [red, green, blue].map(place),
        })
    }

    /// The layout of an image of `depth` bits whose colours are those of
    /// `visual`, as `setup`, what the server said of itself when the
    /// connection opened, has both.
    pub(crate) fn of(setup: &Setup, depth: u8, visual: Visualid) -> Result<Self, Error> {
        let mut formats = setup.pixmap_formats.iter();
        let format = formats.find(|format| format.depth == depth);
        let depths = setup.roots.iter().flat_map(|screen| &screen.allowed_depths);
        let mut visuals = depths.flat_map(|depth| &depth.visuals);
        let visual = visuals.find(|listed| listed.visual_id == visual);
        let (Some(format), Some(visual)) = (format, visual) else {
            return Err(unread(depth, 0, [0; 3]));
        };
        Self::new(
            depth,
            format.bits_per_pixel,
            format.scanline_pad,
            setup.image_byte_order == ImageOrder::MSB_FIRST,
            [visual.red_mask, visual.green_mask, visual.blue_mask],
        )
    }

    /// `data`, an image of `width` by `height` pixels in this layout, as
    /// red, green and blue. Data too short for that size is `io`.
    pub(crate) fn rgb(&self, data: &[u8], width: u32, height: u32) -> Result<Vec<u8>, Error> {
        let (width, height) = (width as usize, height as usize);
        let used = width * self.bytes;
        let row = (used * 8).div_ceil(self.pad) * self.pad / 8;
        if row == 0 || data.len() / row < height {
            return Err(Error::new(
                ErrorCode::Io,
                format!(
                    "the X server sent {} bytes for a picture of {width}x{height} pixels",
                    data.len()
                ),
            ));
        }
        let mut rgb = Vec::with_capacity(width * height * 3);
        for row in data.chunks_exact(row).take(height) {
            for pixel in row[..used].chunks_exact(self.bytes) {
                rgb.extend(self.colours.map(|colour| pixel[colour]));
            }
        }
        Ok(rgb)
    }
}

/// The error for a layout that is not converted.
fn unread(depth: u8, bits: u8, [red, green, blue]: [u32; 3]) -> Error {
    Error::new(
        ErrorCode::Unsupported,
        format!(
            "offhand reads pictures of 24 or 32 bits of colour with a byte each of red, green \
             and blue, and the X server keeps this one in {depth} bits ({bits} bits a pixel, \
             red {red:#x}, green {green:#x}, blue {blue:#x})"
        ),
    )
}
