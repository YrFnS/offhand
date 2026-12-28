//! The pixels of an X image as core wants them: red, green and blue, a byte
//! each, row by row with no gap. Nothing here asks the server.
//!
//! The server says how it lays an image out when the connection opens: the
//! bits a pixel takes and the bits a row is padded to, for each depth, the
//! order of a pixel's bytes, and for each visual which bits of a pixel hold
//! red, green and blue. Converted are the layouts whose visual names those
//! bits, in 8, 16, 24 or 32 bits a pixel, either byte order, rows padded to
//! whole bytes: depths of 30 and 16 as well as 24 and 32, each colour brought
//! to a byte. A visual that names no such bits is refused, as one of depth 8
//! whose pixels are numbers of a table of colours. What a 32-bit visual holds
//! beside the colours, its alpha, is never read, so no picture comes out
//! transparent.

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
    /// How many bytes a pixel takes: 1 to 4.
    bytes: usize,
    /// How many bits a row is filled up to a multiple of.
    pad: usize,
    /// Whether a pixel's highest byte comes first.
    msb_first: bool,
    /// Where in a pixel red, green and blue are.
    colours: [Colour; 3],
}

/// The bits of a pixel that hold one colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Colour {
    /// How far above the lowest bit they begin.
    shift: u32,
    /// The most they hold: the colour at its brightest.
    most: u32,
}

impl Colour {
    /// The colour that `mask` names, or None when it names no bit, bits that
    /// are apart, or more than a pixel's channel has anywhere (16).
    fn of(mask: u32) -> Option<Self> {
        if mask == 0 {
            return None;
        }
        let shift = mask.trailing_zeros();
        let most = mask >> shift;
        (most.leading_zeros() + most.count_ones() == 32 && most <= 0xffff)
            .then_some(Self { shift, most })
    }

    /// The bits of a pixel that hold `value`, from 0 to 255: the nearest to
    /// it they can.
    fn write(self, value: u8) -> u32 {
        ((u32::from(value) * self.most + 127) / 255) << self.shift
    }

    /// The colour in `pixel`, from 0 to 255, to the nearest.
    fn read(self, pixel: u32) -> u8 {
        let held = pixel >> self.shift & self.most;
        if self.most == 0xff {
            return held as u8;
        }
        // At most 255, as `held` is at most `most`.
        ((held * 255 + self.most / 2) / self.most) as u8
    }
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
        let known = matches!(bits, 8 | 16 | 24 | 32) && pad > 0 && pad.is_multiple_of(8);
        // A colour above the bits of a pixel would read as black.
        let fits = masks
            .iter()
            .all(|mask| mask.leading_zeros() + u32::from(bits) >= 32);
        let [Some(red), Some(green), Some(blue)] = masks.map(Colour::of) else {
            return Err(unread(depth, bits, masks));
        };
        if !known || !fits {
            return Err(unread(depth, bits, masks));
        }
        Ok(Self {
            bytes: usize::from(bits / 8),
            pad: usize::from(pad),
            msb_first,
            colours: [red, green, blue],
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

    /// The pixel that shows `rgb`.
    pub(crate) fn pixel(&self, rgb: [u8; 3]) -> u32 {
        let each = self.colours.iter().zip(rgb);
        each.fold(0, |pixel, (colour, value)| pixel | colour.write(value))
    }

    /// How many bytes a row of `width` pixels takes.
    pub(crate) fn row(&self, width: u32) -> usize {
        (width as usize * self.bytes * 8).div_ceil(self.pad) * self.pad / 8
    }

    /// `rgb`, rows of `width` pixels of red, green and blue, as an image in
    /// this layout: what `rgb` undoes.
    pub(crate) fn image(&self, rgb: &[u8], width: u32) -> Vec<u8> {
        let row = self.row(width);
        let rows = rgb.chunks_exact(width.max(1) as usize * 3);
        let mut image = Vec::with_capacity(rows.len() * row);
        for (at, colours) in rows.enumerate() {
            for colour in colours.as_chunks::<3>().0 {
                let pixel = self.pixel(*colour);
                if self.msb_first {
                    image.extend(&pixel.to_be_bytes()[4 - self.bytes..]);
                } else {
                    image.extend(&pixel.to_le_bytes()[..self.bytes]);
                }
            }
            image.resize((at + 1) * row, 0);
        }
        image
    }

    /// `data`, an image of `width` by `height` pixels in this layout, as
    /// red, green and blue. Data too short for that size is `io`.
    pub(crate) fn rgb(&self, data: &[u8], width: u32, height: u32) -> Result<Vec<u8>, Error> {
        let (width, height) = (width as usize, height as usize);
        let used = width * self.bytes;
        let row = self.row(width as u32);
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
                let next = |all: u32, byte: &u8| all << 8 | u32::from(*byte);
                let pixel = if self.msb_first {
                    pixel.iter().fold(0, next)
                } else {
                    pixel.iter().rev().fold(0, next)
                };
                rgb.extend(self.colours.map(|colour| colour.read(pixel)));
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
            "offhand reads pictures whose pixels hold red, green and blue, and the X server \
             keeps this one in {depth} bits ({bits} bits a pixel, red {red:#x}, green \
             {green:#x}, blue {blue:#x}), where the numbers may be those of a table of colours"
        ),
    )
}
