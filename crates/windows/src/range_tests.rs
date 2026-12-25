use windows::Win32::UI::Accessibility::{
    UIA_EditControlTypeId, UIA_ProgressBarControlTypeId, UIA_ScrollBarControlTypeId,
    UIA_SliderControlTypeId, UIA_SpinnerControlTypeId,
};

use crate::mapping::{Properties, Setting, capabilities, value_may_be_read};
use crate::range::{is_one, number, refusal};

#[test]
fn a_slider_with_no_other_way_to_set_it_takes_a_number() {
    for framework in ["WPF", "XAML", ""] {
        assert!(is_one(UIA_SliderControlTypeId, framework), "{framework}");
        assert!(is_one(UIA_SpinnerControlTypeId, framework), "{framework}");
        for other in [
            UIA_ProgressBarControlTypeId,
            UIA_ScrollBarControlTypeId,
            UIA_EditControlTypeId,
        ] {
            assert!(!is_one(other, framework), "{other:?}");
        }
    }
    // Their app may never hear of it, or they are set another way.
    for framework in ["Win32", "WinForm", "Chrome"] {
        assert!(!is_one(UIA_SliderControlTypeId, framework), "{framework}");
    }
}

#[test]
fn a_slider_is_set_unless_it_is_read_only_and_its_number_is_read_all_the_same() {
    for (fixed, setting) in [(false, Setting::Range), (true, Setting::Nothing)] {
        let slider = Properties {
            range: true,
            setting: Setting::Nothing.or_range(Some(fixed)),
            ..Properties::default()
        };
        assert_eq!(slider.setting, setting);
        assert_eq!(capabilities(&slider).set_value, !fixed);
        assert!(!capabilities(&slider).chosen);
        assert!(value_may_be_read(&slider));
    }
    // What takes a text already is set by that, and what has no range not at all.
    assert_eq!(Setting::Text.or_range(Some(false)), Setting::Text);
    assert_eq!(Setting::Nothing.or_range(None), Setting::Nothing);
    let secret = Properties {
        range: true,
        password: true,
        ..Properties::default()
    };
    assert!(!value_may_be_read(&secret));
}

#[test]
fn a_number_outside_the_range_or_for_a_read_only_slider_is_refused() {
    let range = (0.0, 10.0);
    for taken in ["0", "10", " 2.5 ", "+7", "1e1"] {
        assert_eq!(refusal(taken, range, false), None, "{taken}");
    }
    for outside in ["10.01", "-1", "1e9"] {
        let why = refusal(outside, range, false).expect("it is outside");
        assert!(why.contains("0 to 10"), "{why}");
    }
    for none in ["", "loud", "NaN", "inf", "5%"] {
        let why = refusal(none, range, false).expect("it is no number");
        assert!(why.contains("a number"), "{why}");
    }
    assert!(refusal("5", range, true).is_some());
    // A range that says nothing takes nothing.
    assert!(refusal("5", (f64::NAN, f64::NAN), false).is_some());
    assert_eq!(number("+7"), Some(7.0));
}
