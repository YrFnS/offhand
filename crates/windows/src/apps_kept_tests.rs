//! Which entries of the Start menu the `[apps]` settings leave to `open`.

use offhand_core::config::Apps;
use offhand_core::error::ErrorCode;
use offhand_core::platform::OpenTarget;

use crate::apps_kept::{among, shows};

const MENU: [(&str, &str); 3] = [
    ("Character Map", "charmap.exe"),
    ("Google Chrome", "chrome"),
    ("Paint", "mspaint.exe"),
];

fn hidden(name: &str) -> Apps {
    Apps {
        hidden: vec![name.to_owned()],
        only: String::new(),
    }
}

fn only(name: &str) -> Apps {
    Apps {
        hidden: Vec::new(),
        only: name.to_owned(),
    }
}

/// The names of the entries that `open` of `name` may pick from.
fn left(kept: &Apps, name: &str) -> Result<Vec<&'static str>, ErrorCode> {
    let read = |entry: &(&str, &str)| {
        let names = vec![entry.0.to_owned(), entry.1.to_owned()];
        (entry.0.to_owned(), names)
    };
    among(MENU.to_vec(), kept, name, read)
        .map(|left| left.into_iter().map(|(name, _)| name).collect())
        .map_err(|error| error.code)
}

#[test]
fn an_entry_is_kept_out_by_its_name_or_its_program() {
    for name in ["charmap", "Character Map", "CHARMAP.EXE"] {
        let kept = hidden(name);
        let rest = Ok(vec!["Google Chrome", "Paint"]);
        assert_eq!(left(&kept, "Paint"), rest, "{name}");
        let refused = Err(ErrorCode::Refused);
        assert_eq!(left(&kept, " character map "), refused, "{name}");
    }
    assert_eq!(left(&only("chrome"), "chrome"), Ok(vec!["Google Chrome"]));
    assert_eq!(left(&only("chrome"), "Paint"), Err(ErrorCode::Refused));
}

#[test]
fn a_folder_goes_to_the_file_explorer_only_where_that_is_not_kept_out() {
    let folder = OpenTarget::Folder("C:\\Users".to_owned());
    let code = |kept: &Apps| shows(&folder, kept).map_err(|error| error.code);
    assert_eq!(code(&Apps::default()), Ok(()));
    assert_eq!(code(&hidden("notepad")), Ok(()));
    assert_eq!(code(&hidden("Explorer.exe")), Err(ErrorCode::Refused));
    assert_eq!(code(&only("notepad")), Err(ErrorCode::Refused));
}

/// No program has such a scheme, so nothing shows that its app is not one
/// that is kept out.
#[test]
fn an_address_that_no_known_app_opens_is_refused_while_an_app_is_kept_out() {
    let address = OpenTarget::Address("offhand-no-such-scheme:one".to_owned());
    let refused = shows(&address, &hidden("notepad")).unwrap_err();
    assert_eq!(refused.code, ErrorCode::Refused);
    assert!(shows(&address, &Apps::default()).is_ok());
}
