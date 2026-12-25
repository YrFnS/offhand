//! The built-in words on buttons as apps label them, in English and in
//! Arabic, and the fields that take the details of a payment card.

use super::{Decision, check};
use crate::actions::parse_line;
use crate::config::Config;
use crate::perception::{Capabilities, Element, Role, State};

/// A file that takes every word out that a setting can take out.
const NO_WORDS: &str = "[safety]\nrisk_words = []";

fn control(role: Role, name: &str) -> Element {
    Element {
        id: 1,
        depth: 0,
        role,
        name: name.to_owned(),
        value: None,
        state: State::default(),
        bounds: None,
        capabilities: Capabilities::default(),
    }
}

/// What the gate of the config `file` says of `line` on `on`.
fn decide(file: &str, line: &str, on: &Element) -> Decision {
    let rules = Config::from_toml(file).unwrap().risk_rules().unwrap();
    check(&parse_line(line).unwrap(), Some(on), None, &rules)
}

/// Whether a click on a button called `name` is asked about.
fn asks(file: &str, name: &str) -> bool {
    let decision = decide(file, "click #1", &control(Role::Button, name));
    matches!(decision, Decision::Confirm(_))
}

#[test]
fn an_arabic_button_that_sends_pays_or_deletes_asks_whatever_a_file_lists() {
    for name in [
        // Send, send now, send anyway, send again, save and send, publish,
        // save and publish, submit the application.
        "إرسال",
        "أرسل الآن",
        "أرسِل على أي حال",
        "إعادة الإرسال",
        "حفظ وإرسال",
        "نشر",
        "حفظ ونشر",
        "تقديم الطلب",
        // Pay, pay the bill, pay now, checkout, on to checkout in four
        // wordings, buy a ticket, buy now, donate now, renew, transfer.
        "دفع",
        "دفع الفاتورة",
        "ادفع الآن",
        "الدفع",
        "الدفع الآن",
        "المتابعة إلى الدفع",
        "المتابعة للدفع",
        "المتابعة بالدفع",
        "متابعة للسداد",
        "تأكيد الدفع",
        "شراء تذكرة",
        "اشترِ الآن",
        "تبرَّع الآن",
        "تجديد الاشتراك",
        "تحويل",
        "تأكيد التحويل",
        // Delete, delete all, delete for everyone, confirm deletion, remove,
        // remove and delete, end and delete, erase all, discard.
        "حذف",
        "حذف الكل",
        "احذف للجميع",
        "تأكيد الحذف",
        "إزالة",
        "إزالة وحذف الرسائل",
        "إنهاء المجموعة وحذف الرسائل",
        "مسح الكل",
        "تجاهل",
        // Delete from history, in Chrome.
        "الحذف من السجلّ",
        // Submit, the journal entries and the salary slips, in ERPNext.
        "تسجيل",
        "تسجيل قيود اليومية",
        "الموافقة كشف الرواتب",
    ] {
        for file in ["", NO_WORDS] {
            assert!(asks(file, name), "{name} with {file:?}");
        }
    }
}

#[test]
fn an_arabic_button_that_closes_or_signs_out_asks_until_a_file_sets_the_list() {
    for name in [
        "إغلاق",
        "خروج",
        "تسجيل الخروج",
        "إلغاء الاشتراك",
        "إيقاف التشغيل",
        "أعِد التشغيل",
        // Apply, on the filters of an ERPNext list, and submit elsewhere.
        "تقديم",
    ] {
        assert!(asks("", name), "{name}");
        assert!(!asks(NO_WORDS, name), "{name}");
    }
}

#[test]
fn an_arabic_word_is_the_same_however_it_is_written() {
    // With its hamza and without, with vowel marks, stretched, with the last
    // letter's dots and without, and with the yeh and kaf of a Persian
    // keyboard.
    for name in [
        "إرسال",
        "ارسال",
        "أرسِلْ",
        "حَذْف",
        "حـــذف",
        "إزالة",
        "ازاله",
        "إلي الدفع",
        "اشتر\u{6cc} الآن",
        "تأ\u{6a9}يد الدفع",
    ] {
        assert!(asks("", name), "{name}");
    }
    let file = "[safety]\nrisk_words = [\"أرشفة\"]";
    assert!(asks(file, "ارشفه الكل"));
}

#[test]
fn an_arabic_control_that_only_shares_a_word_is_not_asked_about() {
    for name in [
        // Payment method, cash on delivery, log in, scan a code, draw a
        // blood sample, donate blood, ignore the warning, refer the patient.
        "طريقة الدفع",
        "الدفع عند الاستلام",
        "تسجيل الدخول",
        "مسح ضوئي",
        "سحب",
        "سحب عينة دم",
        "تبرع بالدم",
        "تجاهل التحذير",
        "تحويل المريض",
        // ERPNext: purchase order, purchase settings, create a payment
        // request, convert to a group, conversion factor, order confirmation
        // number, dispatch address, sent on, undo sending.
        "أمر شراء",
        "إعدادات الشراء",
        "إنشاء طلب دفع",
        "تحويل إلى تصنيف (مجموعة)",
        "عامل تحويل",
        "رقم تأكيد الطلب",
        "عنوان الإرسال",
        "تم الإرسال",
        "إلغاء الإرسال",
        // A removable disk, a puzzle, save, cancel, deleted messages.
        "قرص قابل للإزالة",
        "بازل",
        "حفظ",
        "إلغاء",
        "الرسائل المحذوفة",
    ] {
        assert!(!asks("", name), "{name}");
    }
}

#[test]
fn more_buttons_that_pay_ask_whatever_a_file_lists() {
    for name in [
        "Payment",
        "Make payment",
        "Confirm payment of $40",
        "Continue to payment",
        "Place your order",
        "Confirm order",
        "Renew",
        "Donate now",
        "Top up",
        "Bid now",
        "Place bid",
    ] {
        for file in ["", NO_WORDS] {
            assert!(asks(file, name), "{name} with {file:?}");
        }
    }
    // A link to what was paid, a dose taken twice a day, and buttons that
    // open a draft.
    for name in [
        "Payment history",
        "Back to payment methods",
        "BID",
        "Reply",
        "Forward",
    ] {
        assert!(!asks("", name), "{name}");
    }
}

#[test]
fn a_button_that_shows_its_total_is_asked_about_in_any_currency() {
    for name in [
        "Payment $40.00",
        "Payment (IQD 25,000)",
        "الدفع 250.00 ر.س",
        "الدفع ٢٥٬٠٠٠ د.ع",
        "الدفع (1)",
        "الدفع 25,000 دينار عراقي",
        "Payment 10 KWD",
        "تحويل 500 جنيه",
    ] {
        assert!(asks(NO_WORDS, name), "{name}");
    }
    for name in ["Payment method 1", "Payment terms", "$40"] {
        assert!(!asks("", name), "{name}");
    }
}

#[test]
fn text_for_a_field_that_takes_card_details_asks_whatever_a_file_lists() {
    let why = |does: &str| Decision::Confirm(format!("{does} a field for card details"));
    for name in [
        "Card number",
        "Card number *",
        "Credit or debit card number",
        "Card no.",
        "cardNumber",
        "CVV / CVC",
        "CVC",
        "CVC number",
        "Card CVC",
        "Security code",
        "رقم البطاقة",
        "أدخل رقم البطاقة",
        "رقم بطاقة الائتمان",
        "رقم بطاقة كي كارد",
        "رقم البطاقة الائتمانية",
        "رمز الأمان",
        "رمز التحقق من البطاقة (CVC)",
    ] {
        let field = control(Role::TextField, name);
        for (line, does) in [
            ("type \"4111\"", "types into"),
            ("set #1 \"4111\"", "sets"),
            ("key 4", "types into"),
        ] {
            for file in ["", NO_WORDS] {
                assert_eq!(decide(file, line, &field), why(does), "{line}, {name}");
            }
        }
        // To put the keyboard there, or leave it, enters nothing.
        for line in ["click #1", "focus #1", "key tab"] {
            assert_eq!(decide("", line, &field), Decision::Allow, "{line}, {name}");
        }
    }
}

#[test]
fn a_field_for_another_card_or_a_control_that_takes_no_text_is_not_a_card_field() {
    for name in [
        "رقم البطاقة الوطنية",
        "ID card number",
        "Insurance card number",
        "CVC insertion date",
        "Credit Card",
        "Card title",
        "Postal code",
    ] {
        let field = control(Role::TextField, name);
        let typed = decide("", "type \"4111\"", &field);
        assert_eq!(typed, Decision::Allow, "{name}");
    }
    let document = control(Role::Document, "Card number formats.docx");
    assert_eq!(decide("", "type \"4\"", &document), Decision::Allow);
    // A closed list of saved cards: the line chooses one.
    let mut saved = control(Role::ComboBox, "Card number");
    saved.capabilities.chosen = true;
    let choose = "set #1 \"Visa ending 1111\"";
    assert_eq!(decide("", choose, &saved), Decision::Allow);
    // A list that takes text, and a number box, which a browser gives a role
    // of its own.
    saved.capabilities.chosen = false;
    assert_ne!(decide("", choose, &saved), Decision::Allow);
    (
        saved.capabilities.set_value,
        saved.capabilities.option_or_text,
    ) = (true, true);
    assert_ne!(decide("", choose, &saved), Decision::Allow);
    // The option it may choose is judged by its name all the same.
    saved.name = "What to do".to_owned();
    assert_ne!(decide("", "set #1 \"Delete all\"", &saved), Decision::Allow);
    assert_eq!(decide("", "set #1 \"Keep all\"", &saved), Decision::Allow);
    let number = control(Role::Other, "CVV");
    assert_ne!(decide("", "type \"123\"", &number), Decision::Allow);
}

#[test]
fn a_reason_names_an_arabic_word_in_english() {
    for (name, word) in [
        ("حذف", "delete"),
        ("إرسال", "send"),
        ("الدفع", "pay"),
        ("تسجيل", "submit"),
        ("إغلاق", "close"),
    ] {
        let why = format!("\"{name}\" matches the risk word `{word}`");
        let button = control(Role::Button, name);
        assert_eq!(decide("", "click #1", &button), Decision::Confirm(why));
    }
    // A word of a file is named as the file has it.
    let file = "[safety]\nrisk_words = [\"أرشفة\"]";
    let button = control(Role::Button, "أرشفة");
    let why = "\"أرشفة\" matches the risk word `ارشفه`".to_owned();
    assert_eq!(decide(file, "click #1", &button), Decision::Confirm(why));
}
