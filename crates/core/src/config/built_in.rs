//! The risk words and shortcuts offhand comes with, in two kinds. The fixed
//! ones name what Safety in `AGENTS.md` makes wait for a person: sending,
//! paying and deleting. They always count, and no setting takes one away,
//! because the agent that offhand serves can edit the config file. The
//! default ones are the values of `safety.risk_words` and
//! `safety.risk_keys` when a file does not set them: a file that sets one
//! replaces that list, and the fixed entries count beside it.
//!
//! The words are English and Arabic. The Arabic ones are those that
//! ERPNext, Signal and Bagisto put on such buttons in Arabic, and the
//! other forms of the same words. How a word is written does not matter
//! (see `normalize` in `safety/rules.rs`).

use crate::safety::NameWords;

/// The words that always make a control risky to press.
pub(super) const RISKY: &[NameWords] = &[
    NameWords {
        within: &[
            "send",
            "post",
            "publish",
            "submit",
            "pay",
            "buy",
            "purchase",
            "checkout",
            "check out",
            "place order",
            "order now",
            "subscribe",
            "renew",
            "donate",
            "top up",
            "topup",
            "add funds",
            "bid now",
            "place bid",
            "transfer",
            "withdraw",
            "delete",
            "remove",
            "erase",
            "discard",
            "empty",
        ],
        alone: &["payment"],
        ..NameWords::NONE
    },
    NameWords {
        shown: Some("pay"),
        within: &[
            "place an order",
            "place your order",
            "confirm order",
            "complete order",
            "make payment",
            "make a payment",
            "confirm payment",
            "complete payment",
            "proceed to payment",
            "continue to payment",
            "go to payment",
            "place a bid",
            "place your bid",
            "ادفع",
            "سدد",
            "اشتر",
            "اشتري",
            "اطلب الآن",
            "اشترك",
            "إلى الدفع",
            "المتابعة للدفع",
            "متابعة للدفع",
            "انتقل للدفع",
            "الانتقال للدفع",
            "انقر للدفع",
            "المتابعة بالدفع",
            "قم بالدفع",
            "المتابعة للسداد",
            "متابعة للسداد",
        ],
        first: &[
            // Pay, pay off, buy and renew. Further on in a name each is part
            // of what a thing is called: "purchase order", "payment entry".
            "دفع",
            "سداد",
            "شراء",
            "تجديد",
            // Confirm, complete and carry out a payment or an order. Further
            // on, "order confirmation number".
            "الدفع الآن",
            "متابعة الدفع",
            "إتمام الدفع",
            "إكمال الدفع",
            "أكمل الدفع",
            "إجراء الدفع",
            "تنفيذ الدفع",
            "تأكيد الدفع",
            "إتمام السداد",
            "تأكيد السداد",
            "إتمام الشراء",
            "أكمل الشراء",
            "تأكيد الشراء",
            "إتمام الطلب",
            "إكمال الطلب",
            "أكمل الطلب",
            "تأكيد الطلب",
            "تأكيد الاشتراك",
            "تبرع الآن",
            "إكمال التبرع",
            "شحن رصيد",
            "شحن الرصيد",
            "تعبئة رصيد",
            "تعبئة الرصيد",
        ],
        alone: &[
            // Checkout; with another word, "payment method".
            "الدفع",
            "السداد",
            "الشراء",
            // Subscribe, and subscription.
            "اشتراك",
        ],
    },
    NameWords {
        shown: Some("transfer"),
        first: &[
            "تحويل الآن",
            "تحويل مبلغ",
            "تحويل المبلغ",
            "تحويل الأموال",
            "تحويل رصيد",
            "تحويل الرصيد",
            "إتمام التحويل",
            "تأكيد التحويل",
            "سحب الرصيد",
            "سحب المبلغ",
            "سحب الأموال",
            "تأكيد السحب",
        ],
        // With another word, to convert, or to refer a patient.
        alone: &["تحويل"],
        ..NameWords::NONE
    },
    NameWords {
        shown: Some("send"),
        within: &["إرسال", "أرسل", "إعادة الإرسال", "تأكيد الإرسال"],
        alone: &["الإرسال"],
        ..NameWords::NONE
    },
    NameWords {
        shown: Some("publish"),
        within: &["انشر"],
        first: &["نشر", "تأكيد النشر"],
        ..NameWords::NONE
    },
    NameWords {
        shown: Some("submit"),
        within: &[
            "تقديم طلب",
            "تقديم الطلب",
            // Submit the journal entries and the salary slips, in ERPNext.
            "تسجيل قيود اليومية",
            "الموافقة كشف الرواتب",
        ],
        // As ERPNext words it; with another word, to log in or out.
        alone: &["تسجيل"],
        ..NameWords::NONE
    },
    NameWords {
        shown: Some("delete"),
        within: &[
            "حذف",
            "احذف",
            "تأكيد الحذف",
            "إزالة",
            "أزل",
            "تأكيد الإزالة",
            "محو",
            "مسح الكل",
            "امسح الكل",
            "مسح البيانات",
            "إفراغ",
            "تفريغ السلة",
            "تجاهل التغييرات",
        ],
        first: &["الحذف", "الإزالة"],
        alone: &[
            // As ERPNext words it in capitals.
            "يمسح",
            // Discard; with another word, to ignore a warning.
            "تجاهل",
        ],
    },
];

/// The words that name a field for the number or the security code of a
/// payment card. Typing there always needs approval, as typing a password
/// does. An identity, insurance or patient card has a number too, so "card
/// number" counts only where a name begins with it.
pub(super) const CARD: NameWords = NameWords {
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

/// The English part of `default_words`.
const DEFAULT_WORDS: [&str; 12] = [
    "unsubscribe",
    "uninstall",
    "quit",
    "exit",
    "close",
    "sign out",
    "sign off",
    "log out",
    "log off",
    "logout",
    "shut down",
    "restart",
];

/// The Arabic part of `default_words`, each with what a reason calls it.
pub(super) const DEFAULT_ARABIC: [(&str, &str); 12] = [
    // On the filters of an ERPNext list, apply.
    ("تقديم", "submit"),
    ("إلغاء الاشتراك", "unsubscribe"),
    ("إلغاء التثبيت", "uninstall"),
    ("خروج", "exit"),
    ("الخروج", "exit"),
    ("إغلاق", "close"),
    ("أغلق", "close"),
    ("إيقاف التشغيل", "shut down"),
    ("إعادة التشغيل", "restart"),
    ("إعادة تشغيل", "restart"),
    ("أعد التشغيل", "restart"),
    ("أعد تشغيل", "restart"),
];

/// `safety.risk_words` when a config file does not set it.
pub(super) fn default_words() -> Vec<String> {
    let arabic = DEFAULT_ARABIC.into_iter().map(|(word, _)| word);
    let words = DEFAULT_WORDS.into_iter().chain(arabic);
    words.map(str::to_owned).collect()
}

/// Shortcuts that always need approval.
pub(super) const FIXED_KEYS: [&str; 3] = ["shift+delete", "ctrl+enter", "meta+enter"];

/// `safety.risk_keys` when a config file does not set it.
pub(super) const DEFAULT_KEYS: [&str; 10] = [
    "alt+f4",
    "ctrl+f4",
    "ctrl+q",
    "ctrl+shift+q",
    "ctrl+w",
    "ctrl+shift+w",
    "meta+q",
    "meta+shift+q",
    "meta+w",
    "meta+shift+w",
];

/// The `fixed` entries, and after them those of the `setting`.
pub(super) fn with(fixed: &[&str], setting: &[String]) -> Vec<String> {
    let fixed = fixed.iter().map(|&entry| entry.to_owned());
    fixed.chain(setting.iter().cloned()).collect()
}
