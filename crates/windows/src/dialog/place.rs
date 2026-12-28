//! Where the parts of the question go in its window. Arithmetic only:
//! nothing here calls the OS.

/// The widest the text is, for lines `line` pixels high: about 90 letters.
pub(crate) const fn widest(line: i32) -> i32 {
    36 * line
}

/// Where the parts of the question are, each as left, top, width, height
/// in pixels from the corner of what the window draws in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Laid {
    pub(crate) size: (i32, i32),
    pub(crate) text: [i32; 4],
    pub(crate) yes: [i32; 4],
    pub(crate) no: [i32; 4],
}

/// Lays out a text of the size `text`, in lines `line` pixels high, with
/// the buttons under it at the right, Cancel last. None when that is larger
/// than `room`: a question is shown whole or not at all.
pub(crate) fn laid(text: (i32, i32), line: i32, room: (i32, i32)) -> Option<Laid> {
    let pad = line;
    let (across, down) = (6 * line, 2 * line);
    let size = (
        text.0.max(2 * across + pad) + 2 * pad,
        text.1 + down + 3 * pad,
    );
    if size.0 > room.0 || size.1 > room.1 {
        return None;
    }
    let top = text.1 + 2 * pad;
    let no = [size.0 - pad - across, top, across, down];
    let yes = [no[0] - pad - across, top, across, down];
    Some(Laid {
        size,
        text: [pad, pad, text.0, text.1],
        yes,
        no,
    })
}
