//! Tests for `whole`: which of two texts of a control is the whole one.
//! `tests/own_whole_text.rs` holds the module against live controls.

use offhand_core::error::ErrorCode;

use super::whole::whole_of;

#[test]
fn a_value_is_the_start_of_the_windows_text_or_a_text_of_its_own() {
    let long = "Apples 12\r\n".repeat(1000);
    // Cut, also in the middle of a character, or with other ends of lines.
    for value in [
        &long[..4095],
        "Apples 12\r\nApp\u{fffd}",
        "Apples 12\rApples",
    ] {
        assert_eq!(whole_of(value, long.clone()), Ok(Some(long.clone())));
    }
    // The window has another text, and the value is not cut: it is shorter
    // or longer than one that is.
    for units in [0, 5, 4094, 4097, 10_008] {
        let value = "x".repeat(units);
        let whole = whole_of(&value, "Pears".to_owned());
        let wanted = (units == 0).then(|| "Pears".to_owned());
        assert_eq!(whole, Ok(wanted), "{units}");
    }
    let cut = whole_of(&"x".repeat(4096), "Pears".to_owned());
    assert_eq!(cut.map_err(|error| error.code), Err(ErrorCode::Unsupported));
}
