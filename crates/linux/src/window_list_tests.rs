use offhand_core::error::{Error, ErrorCode};
use x11rb::protocol::xproto::{Atom, AtomEnum, GetPropertyReply};

use crate::window_list::first_text;

/// The atom of the type `UTF8_STRING`, which each server numbers itself.
const UTF8: Atom = 321;
/// The atom of the type `STRING`, which is Latin-1 and has this number on
/// every server.
const LATIN_1: Atom = 31;

type Read = Result<Option<GetPropertyReply>, Error>;

/// The read of a property of type `kind`, in units of `format` bits.
fn held(kind: Atom, format: u8, value: &[u8]) -> Read {
    Ok(Some(GetPropertyReply {
        format,
        type_: kind,
        value: value.to_vec(),
        ..GetPropertyReply::default()
    }))
}

/// The read of a property the window does not have.
fn unset() -> Read {
    held(x11rb::NONE, 0, b"")
}

/// The title of a window whose `_NET_WM_NAME` and `WM_NAME` read so.
fn title(net_wm_name: Read, wm_name: Read) -> String {
    let title = first_text([net_wm_name, wm_name].into_iter(), UTF8);
    title.expect("no error").expect("a window that is there")
}

#[test]
fn the_latin_1_type_has_its_number() {
    assert_eq!(Atom::from(AtomEnum::STRING), LATIN_1);
}

#[test]
fn a_utf8_name_is_the_title_and_wm_name_is_not_read() {
    let name = "Заметки — ✓ 日本語";
    let title = first_text(
        [held(UTF8, 8, name.as_bytes())]
            .into_iter()
            .chain(std::iter::from_fn(|| panic!("WM_NAME was read"))),
        UTF8,
    );
    assert_eq!(title, Ok(Some(name.to_owned())));
}

#[test]
fn a_latin_1_wm_name_is_the_title_when_there_is_no_utf8_name() {
    // Bytes above 127 are the characters of the same number.
    assert_eq!(title(unset(), held(LATIN_1, 8, b"Caf\xe9 \xa9")), "Café ©");
    // In a UTF-8 name the same bytes would be no character at all.
    assert_eq!(title(held(LATIN_1, 8, b"Caf\xe9"), unset()), "Café");
}

#[test]
fn bytes_that_are_not_utf8_are_marked_and_the_rest_is_kept() {
    let title = title(held(UTF8, 8, b"ab\xff\xfecd"), held(LATIN_1, 8, b"old"));
    assert_eq!(title, "ab\u{fffd}\u{fffd}cd");
}

#[test]
fn a_name_that_is_not_in_bytes_falls_back_to_wm_name() {
    let wide = [b'T', 0, 0, 0, b'i', 0, 0, 0];
    for format in [16, 32] {
        let title = title(held(UTF8, format, &wide), held(LATIN_1, 8, b"Terminal"));
        assert_eq!(title, "Terminal", "{format}");
    }
}

#[test]
fn a_window_with_no_name_in_bytes_has_an_empty_title() {
    assert_eq!(title(unset(), unset()), "");
    assert_eq!(title(held(UTF8, 8, b""), held(LATIN_1, 8, b"")), "");
    assert_eq!(
        title(held(UTF8, 32, &[1, 0, 0, 0]), held(LATIN_1, 16, &[1, 0])),
        ""
    );
}

#[test]
fn a_window_that_is_gone_has_no_title_and_an_error_is_kept() {
    assert_eq!(first_text([Ok(None)].into_iter(), UTF8), Ok(None));
    assert_eq!(first_text([unset(), Ok(None)].into_iter(), UTF8), Ok(None));
    let lost = Error::new(ErrorCode::Io, "the X server stopped answering");
    let reads = [unset(), Err(lost.clone())];
    assert_eq!(first_text(reads.into_iter(), UTF8), Err(lost));
}
