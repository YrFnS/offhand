//! What is said of a list that has more rows than it shows, and of the lists
//! and links of Firefox.

use windows::Win32::UI::Accessibility::{
    UIA_ComboBoxControlTypeId, UIA_EditControlTypeId, UIA_HyperlinkControlTypeId,
};

use crate::mapping::{GECKO, Properties, Setting, capabilities, percent, setting, state};

/// Such a list takes the name of a row with `set`, which the safety gate
/// judges as a click on that row (`chosen`).
#[test]
fn only_a_list_that_finds_its_rows_takes_the_name_of_one() {
    let can = |setting: Setting| {
        let properties = Properties {
            setting,
            ..Properties::default()
        };
        let can = capabilities(&properties);
        (can.set_value, can.chosen)
    };
    assert_eq!(can(Setting::Nothing.or_row(true)), (true, true));
    assert_eq!(can(Setting::Nothing.or_row(false)), (false, false));
    // What takes a value of its own keeps doing so.
    for own in [Setting::Text, Setting::Slider, Setting::Option] {
        assert_eq!(own.or_row(true), own);
    }
}

#[test]
fn a_list_is_at_its_top_or_its_end_only_when_it_is() {
    for (down, said) in [
        (0.0, Some(0)),
        (0.01, Some(1)),
        (40.4, Some(40)),
        (99.99, Some(99)),
        (100.0 - 1e-9, Some(100)),
        (100.0, Some(100)),
        // What the pattern says of an element that does not scroll.
        (-1.0, None),
        (100.5, None),
        (f64::NAN, None),
    ] {
        assert_eq!(percent(down), said, "{down}");
    }
    let scrolled = Properties {
        scrolled: Some(40),
        ..Properties::default()
    };
    assert_eq!(state(&scrolled).scrolled, Some(40));
}

#[test]
fn only_a_field_with_parts_takes_a_date() {
    assert_eq!(Setting::PageDate.or_no_parts(|| true), Setting::PageDate);
    assert_eq!(Setting::PageDate.or_no_parts(|| false), Setting::Nothing);
    let asked = || panic!("nothing else is asked for its parts");
    assert_eq!(Setting::Text.or_no_parts(asked), Setting::Text);
}

/// What Firefox says can be written: its address bar and a field take a text,
/// a `select` the name of an option, and a link nothing, though the call that
/// writes one succeeds.
#[test]
fn firefox_takes_a_value_only_where_it_does_something() {
    for (control_type, text, does) in [
        (UIA_ComboBoxControlTypeId, true, Setting::OptionOrText),
        (UIA_ComboBoxControlTypeId, false, Setting::Option),
        (UIA_EditControlTypeId, true, Setting::Text),
        (UIA_HyperlinkControlTypeId, true, Setting::Nothing),
        (UIA_HyperlinkControlTypeId, false, Setting::Nothing),
    ] {
        let does_it = setting(control_type, GECKO, Some(false), text);
        assert_eq!(does_it, does, "{control_type:?} {text}");
    }
}
