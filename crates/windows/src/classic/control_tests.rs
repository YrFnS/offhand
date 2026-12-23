use std::time::Duration;

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    CB_ADDSTRING, CB_GETCURSEL, CB_SETCURSEL, CBN_SELCHANGE, CBS_DROPDOWNLIST, CreateWindowExW,
    DestroyWindow, LBN_SELCHANGE, SendMessageW, WINDOW_EX_STYLE, WINDOW_STYLE, WS_POPUP,
};
use windows::core::{HSTRING, h, w};

use super::control::{Control, Kind, Turn, command, kind, signed};

#[test]
fn a_control_is_known_by_the_number_it_answers_whatever_its_class_is_called() {
    let forms = "WindowsForms10.SysTabControl32.app.0.34f5582_r6_ad1";
    for (index, wanted) in [
        (65_536, Some(Kind::List)),
        (65_536 + 5, Some(Kind::Combo)),
        (65_536 + 15, Some(Kind::Tab)),
        (65_536 + 17, Some(Kind::Header)),
        (65_536 + 19, Some(Kind::View)),
        (65_536 + 25, Some(Kind::Tree)),
        // A button, a track bar and an up-down control: nothing here.
        (65_536 + 2, None),
        (65_536 + 18, None),
        (65_536 + 22, None),
        // An answer that is no such number.
        (1, None),
        (-1, None),
    ] {
        assert_eq!(kind(index, forms), wanted, "{index}");
    }
}

#[test]
fn a_control_that_answers_no_number_is_known_by_its_real_class() {
    assert_eq!(kind(0, "ListBox"), Some(Kind::List));
    assert_eq!(kind(0, "ComboLBox"), Some(Kind::Options));
    assert_eq!(kind(65_536, "ComboLBox"), Some(Kind::Options));
    assert_eq!(kind(0, "ComboBox"), Some(Kind::Combo));
    assert_eq!(kind(0, "SysHeader32"), Some(Kind::Header));
    // A part of a name is no name.
    assert_eq!(kind(0, "MyListBox"), None);
    assert_eq!(kind(0, "Chrome_WidgetWin_1"), None);
    assert_eq!(kind(0, ""), None);
    // The number comes first.
    assert_eq!(kind(65_536 + 2, "ListBox"), None);
}

#[test]
fn the_no_of_a_32_bit_app_is_no_place_in_a_list() {
    // From a 64-bit app, and from a 32-bit one.
    assert_eq!(signed(usize::MAX), -1);
    assert_eq!(signed(0xFFFF_FFFF), -1);
    for place in [0, 1, 70_000] {
        assert_eq!(signed(place), place as isize);
    }
}

#[test]
fn a_choice_is_made_or_given_up_by_whoever_is_first() {
    let turn = Turn::default();
    // The caller's copy, and that of the thread that chooses.
    assert!(turn.clone().give_up());
    assert!(turn.begin().is_err());
    let turn = Turn::default();
    assert!(turn.clone().begin().is_ok());
    assert!(!turn.give_up());
}

/// A combo box of fixed options that is never shown, with its second chosen.
struct Fixed(HWND);

impl Fixed {
    fn new(options: [&HSTRING; 2]) -> Self {
        let (class, ex) = (w!("COMBOBOX"), WINDOW_EX_STYLE(0));
        let style = WS_POPUP | WINDOW_STYLE(CBS_DROPDOWNLIST as u32);
        // SAFETY: the class is a literal that ends in a zero.
        let made = unsafe {
            CreateWindowExW(ex, class, None, style, 0, 0, 90, 90, None, None, None, None)
        };
        let fixed = Self(made.expect("Windows makes the combo box"));
        for option in options {
            fixed.send(CB_ADDSTRING, 0, option.as_ptr() as isize);
        }
        fixed.send(CB_SETCURSEL, 1, 0);
        fixed
    }

    fn send(&self, message: u32, w: usize, l: isize) -> isize {
        // SAFETY: the window is this thread's own, and `l` is a number or a
        // string that ends in a zero.
        unsafe { SendMessageW(self.0, message, Some(WPARAM(w)), Some(LPARAM(l))) }.0
    }

    fn chosen(&self) -> isize {
        self.send(CB_GETCURSEL, 0, 0)
    }

    fn control(&self) -> Control {
        Control::new(self.0, Duration::from_secs(3))
    }
}

impl Drop for Fixed {
    fn drop(&mut self) {
        // SAFETY: the window is this thread's own.
        _ = unsafe { DestroyWindow(self.0) };
    }
}

#[test]
fn an_option_is_not_chosen_when_the_one_at_its_place_has_another_name() {
    let fixed = Fixed::new([h!("Apples"), h!("Pears")]);
    for closes in [false, true] {
        let chosen = fixed.control().choose(0, h!("Plums"), closes);
        assert!(chosen.is_err(), "closes {closes}");
        assert_eq!(fixed.chosen(), 1, "closes {closes}");
    }
}

#[test]
fn an_option_with_half_a_character_in_its_name_is_chosen() {
    // The first half of an emoji, which no name read as text can hold.
    let half = HSTRING::from_wide(&[0x41, 0xD83D]);
    let name = HSTRING::from(half.to_string_lossy());
    assert_ne!(name, half);
    for closes in [false, true] {
        let fixed = Fixed::new([&half, h!("Pears")]);
        let chosen = fixed.control().choose(0, &name, closes);
        assert!(chosen.is_ok(), "closes {closes}: {chosen:?}");
        assert_eq!(fixed.chosen(), 0, "closes {closes}");
    }
}

#[test]
fn the_command_to_a_parent_holds_the_notice_above_the_id_of_the_control() {
    assert_eq!(command(4, LBN_SELCHANGE), 0x0001_0004);
    assert_eq!(command(0x12, CBN_SELCHANGE), 0x0001_0012);
    // An id is 16 bits there: Windows Forms gives its controls larger ones.
    assert_eq!(command(0x0011_2E0A, LBN_SELCHANGE), 0x0001_2E0A);
    assert_eq!(command(-1, 5), 0x0005_FFFF);
}
