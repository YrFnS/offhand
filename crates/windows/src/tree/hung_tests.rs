//! Tests for `hung`: the words of its two errors, and that no window is
//! not a hung one. No window is made.

use windows::Win32::Foundation::{E_FAIL, ERROR_APP_HANG, HWND};
use windows::core::{Error, HRESULT};

use super::hung::{awake, awake_inside, said};

#[test]
fn a_hung_window_and_one_inside_have_words_of_their_own() {
    let hung = ERROR_APP_HANG.to_hresult();
    let told = |code: HRESULT| said(&Error::from(code)).map(|said| said.message);
    let (window, inside) = (told(hung), told(HRESULT(hung.0 | 0x2000_0000)));
    let (window, inside) = (window.expect("a hung window"), inside.expect("one inside"));
    assert!(window.starts_with("the window is not answering Windows"));
    assert!(inside.starts_with("a window inside the window is not answering Windows"));
    for said in [window, inside] {
        assert!(
            said.ends_with(
                "calls it hung; nothing was asked of its app and nothing was sent to it"
            )
        );
    }
    // Any other failure is not one of a hung window.
    assert_eq!(told(E_FAIL), None);
}

#[test]
fn no_window_is_not_a_hung_one() {
    let none = HWND::default();
    assert!(awake(none).is_ok() && awake_inside(none).is_ok());
}
