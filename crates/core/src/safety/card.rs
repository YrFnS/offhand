//! The fields whose text is nobody's to read: a password field, and one for
//! the number or the security code of a payment card. An app marks the
//! first as such. The second is known by its name alone, so it must be a
//! control that text goes into: a document or a button may be called the
//! same.

use std::sync::LazyLock;

use super::rules::{NameWords, Names};
use crate::perception::{Capabilities, Element, Role};

/// The words that name a field for the number or the security code of a
/// payment card. Typing there always needs approval, as typing a password
/// does. An identity, insurance or patient card has a number too, so "card
/// number" counts only where a name begins with it.
pub(crate) const CARD: NameWords = NameWords {
    shown: None,
    within: &[
        "credit card number",
        "credit card no",
        "debit card number",
        "debit card no",
        "payment card number",
        "bank card number",
        "credit or debit card",
        "your card number",
        "enter card number",
        "the card number",
        "new card number",
        "cardnumber",
        "card verification",
        "security code",
        "cvv",
        "cvv2",
        "ccv",
        "cvn",
        "cvc2",
        "cvc code",
        "cvc number",
        "card cvc",
        "رقم بطاقة الائتمان",
        "رقم بطاقة ائتمان",
        "رقم البطاقة الائتمانية",
        "رقم البطاقة البنكية",
        "رقم بطاقة الدفع",
        "رقم بطاقة الخصم",
        "رقم بطاقة مدى",
        "رقم بطاقة كي كارد",
        "رقم بطاقة فيزا",
        "رقم بطاقة الماستر كارد",
        "رقم بطاقتك",
        "رمز الأمان",
        "رمز التحقق من البطاقة",
        "رمز CVC",
    ],
    first: &["card number", "card no"],
    // With another word a CVC is a catheter, and the Arabic is the number of
    // an identity card.
    alone: &["cvc", "csc", "رقم البطاقة", "أدخل رقم البطاقة"],
};

static NAMES: LazyLock<Names> = LazyLock::new(|| {
    let mut names = Names::default();
    names.add(&CARD);
    names
});

/// True for a control that takes the details of a payment card.
pub(crate) fn takes_card_details(role: Role, name: &str, can: Capabilities) -> bool {
    let takes_text = match role {
        Role::TextField | Role::ComboBox | Role::Other => true,
        Role::Button
        | Role::Link
        | Role::CheckBox
        | Role::RadioButton
        | Role::List
        | Role::ListItem
        | Role::Menu
        | Role::MenuItem
        | Role::Tab
        | Role::TreeItem
        | Role::Slider
        | Role::Window
        | Role::Dialog
        | Role::Group
        | Role::Text
        | Role::Image
        | Role::Document => false,
    };
    takes_text && !can.chosen && NAMES.find(name).is_some()
}

/// True for a text that is a number and nothing else, as the details of a
/// card are: three digits or more and no letter, and none covered as an app
/// covers those of a card it knows, `•••• 1111`.
pub(crate) fn only_a_number(text: &str) -> bool {
    let digits = text.chars().filter(|c| c.is_numeric()).count();
    let other = |c: char| c.is_alphabetic() || matches!(c, '•' | '*' | '●' | '·');
    digits >= 3 && !text.contains(other)
}

/// Why text for `element` is asked about whatever it says, and hidden from
/// the question.
pub(crate) fn secret_field(element: &Element) -> Option<&'static str> {
    if element.state.password {
        Some("types into a password field")
    } else if takes_card_details(element.role, &element.name, element.capabilities) {
        Some("types into a field for card details")
    } else {
        None
    }
}
