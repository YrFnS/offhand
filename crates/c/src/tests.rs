//! The library as C calls it: pointers in, pointers out. The session behind it
//! is tried in `offhand` (`inside_tests`); nothing here needs a screen.

use std::ffi::{CStr, CString, c_char, c_int};
use std::ptr::{self, null, null_mut};

use super::{
    DONE, FAILED, Held, number, offhand_act, offhand_call, offhand_close, offhand_free,
    offhand_observe, offhand_open,
};

const CONFIG: &CStr = c"tests/empty.toml";

/// What a call gave: its code, and its answer, freed as C frees it.
fn answer(call: impl FnOnce(*mut *mut c_char) -> c_int) -> (c_int, Option<String>) {
    let mut given = null_mut();
    let code = call(&raw mut given);
    if given.is_null() {
        return (code, None);
    }
    // SAFETY: a string of the library's, which ends with a zero byte.
    let text = unsafe { CStr::from_ptr(given) };
    let text = text.to_str().expect("UTF-8").to_owned();
    // SAFETY: it came from the call above, and is freed once.
    unsafe { offhand_free(given) };
    (code, Some(text))
}

fn open(mode: &CStr, config: &CStr) -> (*mut Held, c_int, Option<String>) {
    // Not null, to see that a failure clears it.
    let mut session = ptr::dangling_mut::<Held>();
    let name = c"a test".as_ptr();
    let (code, said) = answer(|said| {
        let place = &raw mut session;
        // SAFETY: strings that end with a zero byte, and places to write to.
        unsafe { offhand_open(mode.as_ptr(), null(), config.as_ptr(), name, place, said) }
    });
    (session, code, said)
}

#[test]
fn a_session_answers_until_it_is_closed() {
    let (session, code, said) = open(c"dry-run", CONFIG);
    assert_eq!((code, said), (DONE, None));
    let status = c"status".as_ptr();
    // SAFETY: an open session, a string and a place to write to.
    let (code, said) = answer(|said| unsafe { offhand_call(session, status, null(), said) });
    let said = said.expect("an answer");
    assert_eq!(code, DONE, "{said}");
    let result: serde_json::Value = serde_json::from_str(&said).expect("JSON");
    let text = result["content"][0]["text"].as_str().expect("a text");
    assert!(text.starts_with("mode dry-run"), "{text}");

    let no_json = CString::new("{").expect("a string");
    let (code, said) = answer(|said| {
        // SAFETY: as above.
        unsafe { offhand_call(session, status, no_json.as_ptr(), said) }
    });
    assert_eq!(code, FAILED);
    assert!(said.expect("a reason").contains("not JSON"));
    // SAFETY: an open session that nothing uses after this.
    unsafe { offhand_close(session) };
}

#[test]
fn a_session_that_cannot_open_is_null_and_says_why() {
    let cases = [
        (c"fly", CONFIG, "fly"),
        (c"dry-run", c"no-such.toml", "no-such.toml"),
        (c"\xff", CONFIG, "`mode` is not UTF-8"),
    ];
    for (mode, config, why) in cases {
        let (session, code, said) = open(mode, config);
        assert!(session.is_null());
        assert_eq!(code, FAILED);
        let said = said.expect("a reason");
        assert!(said.contains(why), "{said}");
    }
}

#[test]
fn null_is_answered_where_it_has_no_meaning() {
    let said = |(code, said): (c_int, Option<String>)| {
        assert_eq!(code, FAILED);
        said.expect("a reason")
    };
    // SAFETY: null everywhere is what is tried.
    let opened = answer(|to| unsafe {
        offhand_open(null(), null(), CONFIG.as_ptr(), null(), null_mut(), to)
    });
    assert!(said(opened).contains("`session` is NULL"));
    // SAFETY: as above.
    let read = answer(|to| unsafe { offhand_observe(null_mut(), null(), null_mut(), to) });
    assert!(said(read).contains("`session` is NULL"));

    let (session, _, _) = open(c"dry-run", CONFIG);
    let line = c"wait 1".as_ptr();
    // SAFETY: an open session, and null where that is tried.
    let ran = answer(|to| unsafe { offhand_act(session, null_mut(), line, to) });
    assert!(said(ran).contains("`snapshot` is NULL"));
    let mut snapshot = 1;
    // SAFETY: as above.
    let ran = answer(|to| unsafe { offhand_act(session, &raw mut snapshot, null(), to) });
    assert!(said(ran).contains("`lines` is NULL"));
    // Nobody has to want the answer.
    // SAFETY: as above.
    let code = unsafe { offhand_call(session, null(), null(), null_mut()) };
    assert_eq!(code, FAILED);
    // SAFETY: null is let be, and the session is used no more.
    unsafe {
        offhand_close(session);
        offhand_close(null_mut());
        offhand_free(null_mut());
    }
}

#[test]
fn the_number_of_the_last_reading_is_taken_from_the_answer() {
    assert_eq!(number("snapshot 7\n#1 window \"snapshot 9\""), Some(7));
    let ran = "ran 2 lines\nsnapshot 8 still holds: the window reads as before";
    assert_eq!(number(ran), Some(8));
    assert_eq!(number("stale_ref: snapshot 3 is not the current one"), None);
    assert_eq!(number("snapshot x"), None);
}

/// The header is written by hand, so it is held to what the library has.
#[test]
fn the_header_names_every_function_and_code() {
    let header = include_str!("../include/offhand.h");
    let source = include_str!("lib.rs");
    let functions = source.split("extern \"C\" fn ").skip(1);
    let names: Vec<&str> = functions
        .filter_map(|rest| rest.split('(').next())
        .collect();
    assert_eq!(names.len(), 6, "{names:?}");
    for name in names {
        let declared = format!("{name}(");
        assert_eq!(header.matches(&declared).count(), 1, "{name}");
    }
    for (name, code) in [
        ("DONE", DONE),
        ("REFUSED", super::REFUSED),
        ("FAILED", FAILED),
    ] {
        assert!(header.contains(&format!("#define OFFHAND_{name} {code} ")));
    }
}

/// A C compiler takes the header and the example, as C99 and with no warning.
/// On Linux alone, where the build needs one anyway.
#[cfg(target_os = "linux")]
#[test]
fn a_c_compiler_takes_the_header_and_the_example() {
    let compiled = std::process::Command::new("cc")
        .args(["-std=c99", "-Wall", "-Wextra", "-pedantic", "-Werror"])
        .args(["-fsyntax-only", "-Iinclude", "examples/save.c"])
        .output()
        .expect("a C compiler");
    let said = String::from_utf8_lossy(&compiled.stderr);
    assert!(compiled.status.success(), "{said}");
}
