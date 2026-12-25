//! What is kept of a clipboard, and how a text goes there.

use super::forms::{Keeps, Marks, TEXT, keeps, of, read};

#[test]
fn what_only_its_app_can_give_is_told_from_what_can_be_put_back() {
    // `CF_TEXT`, `CF_DIB`, `CF_UNICODETEXT`, `CF_ENHMETAFILE`, `CF_HDROP`,
    // `CF_LOCALE` and `CF_DIBV5`.
    for format in [1, 8, 13, 14, 15, 16, 17] {
        assert_eq!(keeps(format, None), Keeps::Yes, "{format}");
    }
    // `CF_BITMAP`, `CF_METAFILEPICT`, `CF_PALETTE`, `CF_OWNERDISPLAY`,
    // `CF_DSPTEXT`, `CF_PRIVATEFIRST` and `CF_GDIOBJLAST`.
    for format in [2, 3, 9, 0x80, 0x81, 0x200, 0x3FF] {
        assert_eq!(keeps(format, None), Keeps::No, "{format}");
    }
    assert_eq!(keeps(0xC123, Some("HTML Format")), Keeps::Yes);
    assert_eq!(keeps(0xC123, Some("DataObject")), Keeps::No);
    assert_eq!(keeps(0xC123, Some("FileContents")), Keeps::Never);
}

#[test]
fn a_text_goes_there_marked_with_windows_line_ends_and_reads_back_as_it_was() {
    let marks = Marks::new();
    let forms = of("a\nb\r\nc \u{1F600}", marks);
    assert_eq!(forms.len(), 4, "a text and three marks");
    let text = forms.first().expect("the text");
    assert_eq!(text.format, TEXT);
    assert_eq!(text.bytes.get(..6), Some(&b"a\0\r\0\n\0"[..]));
    assert!(text.bytes.ends_with(&[0, 0]));
    assert_eq!(read(&text.bytes), "a\nb\nc \u{1F600}");
    // What follows the first zero is memory that nobody wrote.
    assert_eq!(read(b"a\0\0\0x\0"), "a");
}
