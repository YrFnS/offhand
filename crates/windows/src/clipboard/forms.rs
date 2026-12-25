//! The forms of what the clipboard holds: which are kept, and what marks a
//! secret.

use offhand_core::error::{Error, ErrorCode};
use windows::Win32::System::DataExchange::RegisterClipboardFormatW;
use windows::core::{PCWSTR, w};

use super::opened::{self, Opened};

/// `CF_UNICODETEXT`.
pub(crate) const TEXT: u32 = 13;
/// `CF_ENHMETAFILE`, the one form kept that is not plain memory.
pub(super) const PICTURE: u32 = 14;

/// One form of what the clipboard holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Form {
    pub(crate) format: u32,
    pub(crate) bytes: Vec<u8>,
}

/// The formats that tell other programs what to leave alone, by the numbers
/// this session of Windows has for their names.
#[derive(Debug, Clone, Copy)]
pub(super) struct Marks {
    /// Password managers put these beside a password.
    shut_out: [u32; 2],
    history: u32,
    cloud: u32,
}

fn registered(name: PCWSTR) -> u32 {
    // SAFETY: every name is a literal that ends in a zero.
    unsafe { RegisterClipboardFormatW(name) }
}

impl Marks {
    pub(super) fn new() -> Self {
        Self {
            shut_out: [
                registered(w!("ExcludeClipboardContentFromMonitorProcessing")),
                registered(w!("Clipboard Viewer Ignore")),
            ],
            history: registered(w!("CanIncludeInClipboardHistory")),
            cloud: registered(w!("CanUploadToCloudClipboard")),
        }
    }

    pub(super) fn shut_out(self) -> bool {
        self.shut_out.into_iter().any(opened::has)
    }

    /// Whether it says anything about Windows' history of the clipboard.
    pub(super) fn history(self) -> bool {
        opened::has(self.history)
    }

    /// Whether it is to stay out of that history: the number there is 0.
    pub(super) fn kept_out_of_history(self, opened: &Opened) -> bool {
        matches!(opened.bytes(self.history, 64), Ok(Some(bytes)) if bytes.iter().all(|&byte| byte == 0))
    }

    /// Whether `format` says something by being there, whatever it holds.
    fn is(self, format: u32) -> bool {
        self.shut_out.contains(&format)
    }
}

/// How a form is kept.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Keeps {
    Yes,
    /// Another form says the same, or it means nothing without its app.
    No,
    /// Only its app can give it, so nothing put back would do.
    Never,
}

/// `name` is what the format is registered as, if it is.
pub(super) fn keeps(format: u32, name: Option<&str>) -> Keeps {
    match (format, name) {
        (_, Some("FileContents")) => Keeps::Never,
        // What OLE asks the app that copied, which has let go by then.
        (_, Some("DataObject" | "Ole Private Data")) => Keeps::No,
        // `CF_BITMAP`, `CF_METAFILEPICT` and `CF_PALETTE`: Windows makes each
        // from the forms beside it that are kept.
        (2 | 3 | 9, _) => Keeps::No,
        // Drawn by its app, for a display only, or private to its window.
        (0x80..=0x3FF, _) => Keeps::No,
        _ => Keeps::Yes,
    }
}

/// Every form there that means something without its app. `refused` when that
/// would not be what the person copied.
pub(super) fn all(opened: &Opened, marks: Marks, most: usize) -> Result<Vec<Form>, Error> {
    let formats = opened.formats();
    let mut kept = Vec::new();
    let mut left = most;
    for &format in &formats {
        match keeps(format, opened::name(format).as_deref()) {
            Keeps::Never => return Err(whole()),
            Keeps::No => continue,
            Keeps::Yes => {}
        }
        // One that its app does not give is one that no paste gets either.
        let bytes = match opened.bytes(format, left)? {
            Some(bytes) => bytes,
            None if marks.is(format) => Vec::new(),
            None => continue,
        };
        left = left.saturating_sub(bytes.len());
        kept.push(Form { format, bytes });
    }
    if kept.is_empty() && !formats.is_empty() {
        return Err(whole());
    }
    Ok(kept)
}

/// `text` as an app puts it there.
pub(crate) fn of_plain(text: &str) -> Form {
    let units = text.encode_utf16().chain([0]);
    Form {
        format: TEXT,
        bytes: units.flat_map(u16::to_le_bytes).collect(),
    }
}

/// `text` as it goes there, marked to stay out of what other programs keep.
/// Each line ends as Windows' own programs end it.
pub(super) fn of(text: &str, marks: Marks) -> Vec<Form> {
    let text = text.replace("\r\n", "\n").replace('\n', "\r\n");
    let mut forms = vec![of_plain(&text)];
    for format in [marks.shut_out[0], marks.history, marks.cloud] {
        // A name that Windows would not register is no format.
        if format != 0 {
            forms.push(Form {
                format,
                bytes: vec![0; 4],
            });
        }
    }
    forms
}

/// The text in the memory of `TEXT`: to its first zero, with every line's end
/// as one `\n`.
pub(super) fn read(bytes: &[u8]) -> String {
    let (units, _) = bytes.as_chunks();
    let units: Vec<u16> = units
        .iter()
        .copied()
        .map(u16::from_le_bytes)
        .take_while(|&unit| unit != 0)
        .collect();
    String::from_utf16_lossy(&units).replace("\r\n", "\n")
}

fn whole() -> Error {
    Error::new(
        ErrorCode::Refused,
        "what the person copied can only be given by the app they copied it in, so it could not \
         be put back afterwards and was left alone",
    )
}
