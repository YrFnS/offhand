use offhand_core::error::{Error, ErrorCode};
use x11rb::protocol::xproto::{Atom, AtomEnum, GetPropertyReply};

use crate::window_list::{first_text, sole_of};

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

/// The titles of the listed windows 1 to 5, by their ids. Window 9 is not
/// listed.
fn titled(id: u32) -> Result<Option<String>, Error> {
    let title = match id {
        1 | 2 => "Notes",
        3 => "notes",
        5 => "Letter",
        _ => panic!("the title of window {id} was read"),
    };
    Ok(Some(title.to_owned()))
}

#[test]
fn a_window_is_the_only_one_when_it_is_listed_and_no_other_of_its_process_has_its_title() {
    // 1, 2, 3 and 5 are of the process 70, 4 of another, and 6 names none.
    let listed = [1, 2, 3, 5].map(|id| (id, Some(70)));
    let listed = [listed.as_slice(), &[(4, Some(71)), (6, None)]].concat();
    let sole = |id, named: &str| sole_of(&listed, id, 70, named, titled);
    assert_eq!(sole(5, "Letter"), Ok(true));
    // Two of the process have the title: neither is the only one.
    assert_eq!(sole(1, "Notes"), Ok(false));
    assert_eq!(sole(2, "Notes"), Ok(false));
    // To the letter: `notes` is another title.
    assert_eq!(sole(3, "notes"), Ok(true));
    // A window that is not listed is not the one: not where none has its
    // title, and not where the one that has it is another window.
    assert_eq!(sole(9, "Popup"), Ok(false));
    assert_eq!(sole(9, "Letter"), Ok(false));
    // The windows of another process, whatever their title, count for
    // nothing, and are not asked for it (`titled` would not answer).
    assert_eq!(
        sole_of(&listed, 4, 71, "Notes", |_| Ok(Some("Notes".to_owned()))),
        Ok(true)
    );
    assert_eq!(sole_of(&[], 1, 70, "Notes", titled), Ok(false));
}

#[test]
fn a_title_that_cannot_be_read_ends_the_count_and_a_window_that_is_gone_is_passed_over() {
    let listed = [(1, Some(70)), (2, Some(70))];
    let lost = Error::new(ErrorCode::Io, "the X server stopped answering");
    let failed = sole_of(&listed, 1, 70, "Notes", |_| Err(lost.clone()));
    assert_eq!(failed, Err(lost));
    // Window 2 closed after it was listed.
    let gone = |id: u32| Ok((id == 1).then(|| "Notes".to_owned()));
    assert_eq!(sole_of(&listed, 1, 70, "Notes", gone), Ok(true));
}
