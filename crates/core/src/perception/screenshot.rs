//! A picture of the screen, no larger than the configured size, and where
//! each of its pixels is on screen.

use miniz_oxide::deflate::compress_to_vec_zlib;

use super::element::Bounds;
use crate::error::{Error, ErrorCode};
use crate::platform::Captured;

/// A captured picture, scaled down when the capture was over the size cap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Screenshot {
    /// The place on screen the picture shows, in screen points.
    pub bounds: Bounds,
    /// The picture's size in pixels.
    pub width: u32,
    pub height: u32,
    /// The size in pixels the platform captured: the picture's own size,
    /// or a larger one when the picture was scaled down.
    pub captured: (u32, u32),
    /// Red, green and blue, one byte each, row by row from the top left.
    rgb: Vec<u8>,
}

impl Screenshot {
    /// The picture of `captured` whose longer side holds at most
    /// `side_pixels` pixels. A larger capture is scaled down, keeping its
    /// shape. A capture whose pixels do not fit its size is `io`.
    pub fn new(captured: Captured, side_pixels: u32) -> Result<Self, Error> {
        let Captured {
            bounds,
            width,
            height,
            rgb,
        } = captured;
        let bytes = (width as usize)
            .checked_mul(height as usize)
            .and_then(|pixels| pixels.checked_mul(3));
        let empty = width == 0 || height == 0 || bounds.width == 0 || bounds.height == 0;
        if empty || bytes != Some(rgb.len()) {
            return Err(Error::new(
                ErrorCode::Io,
                format!(
                    "the platform captured {} bytes for a picture of {width}x{height} pixels",
                    rgb.len()
                ),
            ));
        }
        let (to_width, to_height) = capped(width, height, side_pixels);
        let rgb = if (to_width, to_height) == (width, height) {
            rgb
        } else {
            shrink(&rgb, (width, height), (to_width, to_height))
        };
        Ok(Self {
            bounds,
            width: to_width,
            height: to_height,
            captured: (width, height),
            rgb,
        })
    }

    #[cfg(test)]
    pub(super) fn pixel(&self, x: u32, y: u32) -> [u8; 3] {
        let at = (y * self.width + x) as usize * 3;
        self.rgb[at..at + 3].try_into().unwrap()
    }

    /// Gives the pixel `(x, y)` of the picture this colour.
    pub(super) fn put(&mut self, x: u32, y: u32, colour: [u8; 3]) {
        let at = (y as usize * self.width as usize + x as usize) * 3;
        if let Some(pixel) = self.rgb.get_mut(at..at + 3) {
            pixel.copy_from_slice(&colour);
        }
    }

    /// True when the picture is smaller than what the platform captured.
    pub fn scaled_down(&self) -> bool {
        self.captured != (self.width, self.height)
    }

    /// How many screen points one pixel of the picture covers, across and
    /// down. A pixel `(x, y)` starts at the screen point
    /// `(bounds.x + x * across, bounds.y + y * down)`.
    pub fn scale(&self) -> (f64, f64) {
        (
            f64::from(self.bounds.width) / f64::from(self.width),
            f64::from(self.bounds.height) / f64::from(self.height),
        )
    }

    /// What the picture shows, without its pixels.
    pub const fn shown(&self) -> Shown {
        Shown {
            bounds: self.bounds,
            width: self.width,
            height: self.height,
        }
    }

    /// The screen point in the middle of the picture's pixel `(x, y)`,
    /// counted from the top left. None for a pixel the picture lacks.
    pub fn point(&self, x: u32, y: u32) -> Option<(i32, i32)> {
        self.shown().point(x, y)
    }

    /// The picture as the bytes of a PNG file: eight bits each of red,
    /// green and blue, with no transparency.
    pub fn to_png(&self) -> Vec<u8> {
        let mut header = Vec::with_capacity(13);
        header.extend(self.width.to_be_bytes());
        header.extend(self.height.to_be_bytes());
        // Eight bits a sample, truecolour, then the one compression method
        // and filter method PNG has, and no interlacing.
        header.extend([8, 2, 0, 0, 0]);
        // Each row starts with the filter it was written with: 0, none.
        let row = self.width as usize * 3;
        let mut rows = Vec::with_capacity(self.rgb.len() + self.height as usize);
        for pixels in self.rgb.chunks_exact(row) {
            rows.push(0);
            rows.extend(pixels);
        }
        let mut file = PNG_SIGNATURE.to_vec();
        chunk(&mut file, *b"IHDR", &header);
        chunk(
            &mut file,
            *b"IDAT",
            &compress_to_vec_zlib(&rows, DEFLATE_LEVEL),
        );
        chunk(&mut file, *b"IEND", &[]);
        file
    }
}

/// What a picture shows: its size in pixels and the place on screen those
/// pixels are of. It holds no pixel, so it may be kept where a picture is
/// not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shown {
    /// The place on screen the picture shows, in screen points.
    pub bounds: Bounds,
    /// The picture's size in pixels.
    pub width: u32,
    pub height: u32,
}

impl Shown {
    /// The screen point in the middle of the picture's pixel `(x, y)`,
    /// counted from the top left. None for a pixel the picture lacks.
    pub fn point(&self, x: u32, y: u32) -> Option<(i32, i32)> {
        let along = |pixel: u32, pixels: u32, start: i32, points: u32| {
            if pixel >= pixels {
                return None;
            }
            let middle = (2 * i64::from(pixel) + 1) * i64::from(points) / (2 * i64::from(pixels));
            i32::try_from(i64::from(start) + middle).ok()
        };
        Some((
            along(x, self.width, self.bounds.x, self.bounds.width)?,
            along(y, self.height, self.bounds.y, self.bounds.height)?,
        ))
    }
}

/// The eight bytes every PNG file starts with.
const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n'];

/// How hard the pixels are packed, from 0 to 10: the level zlib uses by
/// default.
const DEFLATE_LEVEL: u8 = 6;

/// Appends one PNG chunk: the length of its data, its name, the data, and
/// the checksum of the name and the data.
fn chunk(file: &mut Vec<u8>, name: [u8; 4], data: &[u8]) {
    // shortcut: the packed pixels go in one chunk, whose length is 32 bits;
    // split them over several if a picture ever packs to 4 GiB.
    file.extend((data.len() as u32).to_be_bytes());
    let named = file.len();
    file.extend(name);
    file.extend(data);
    file.extend(crc32(&file[named..]).to_be_bytes());
}

/// The CRC-32 checksum PNG and zlib use (polynomial 0xEDB88320, reflected).
fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0_u32;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xEDB8_8320 & 0_u32.wrapping_sub(crc & 1));
        }
    }
    !crc
}

/// The size a picture of `width` by `height` pixels is given so that its
/// longer side holds at most `side` pixels. The shape is kept as nearly as
/// whole pixels allow, and no side goes below one pixel.
fn capped(width: u32, height: u32, side: u32) -> (u32, u32) {
    let (longer, side) = (width.max(height), side.max(1));
    if longer <= side {
        return (width, height);
    }
    let scaled = |pixels: u32| {
        let rounded =
            (u64::from(pixels) * u64::from(side) + u64::from(longer) / 2) / u64::from(longer);
        // No more than `side`, which is a u32.
        (rounded as u32).max(1)
    };
    (scaled(width), scaled(height))
}

/// `rgb`, a picture of `from` pixels, as one of `to` pixels, where `to` is
/// the smaller in both directions. Each new pixel is the average of the
/// block of old ones it covers.
fn shrink(rgb: &[u8], from: (u32, u32), to: (u32, u32)) -> Vec<u8> {
    let ((width, height), (to_width, to_height)) = (
        (from.0 as usize, from.1 as usize),
        (to.0 as usize, to.1 as usize),
    );
    // The old pixels the new pixel `at` covers, along one side.
    let block = |at: usize, old: usize, new: usize| at * old / new..((at + 1) * old / new);
    let mut small = Vec::with_capacity(to_width * to_height * 3);
    for y in 0..to_height {
        for x in 0..to_width {
            let (mut sum, mut count) = ([0_u64; 3], 0_u64);
            for row in block(y, height, to_height) {
                for column in block(x, width, to_width) {
                    let pixel = &rgb[(row * width + column) * 3..][..3];
                    for (total, part) in sum.iter_mut().zip(pixel) {
                        *total += u64::from(*part);
                    }
                    count += 1;
                }
            }
            // An average of bytes is a byte.
            small.extend(sum.map(|total| (total / count) as u8));
        }
    }
    small
}
