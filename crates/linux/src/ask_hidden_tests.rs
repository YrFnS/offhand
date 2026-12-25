//! The question for a key, as far as it needs no terminal.

use crate::ask_hidden::answered;

#[test]
fn a_line_is_the_answer_and_ctrl_c_is_none() {
    let given = |line: &[u8]| answered(line.to_vec()).map_err(|error| error.message);
    assert_eq!(given(b"sk-1\n"), Ok(Some("sk-1".to_owned())));
    // Ended by Ctrl+D.
    assert_eq!(given(b"sk-1"), Ok(Some("sk-1".to_owned())));
    assert_eq!(given(b"\n"), Ok(Some(String::new())));
    assert_eq!(given(b"sk-1\x03"), Ok(None));
    assert_eq!(given(b""), Ok(None));
    let error = given(b"sk-\xff\n").unwrap_err();
    assert!(!error.contains("sk"), "{error}");
}
