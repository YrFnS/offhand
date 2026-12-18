//! What `open` reads a text as, and whether the gate asks about it: one
//! table, read here by `OpenTarget::of` and by the gate, and run through a
//! session in `session/open_tests.rs`.

use super::open::OpenTarget;
use crate::actions::Command;
use crate::error::ErrorCode;
use crate::safety::{Decision, RiskRules, check};

/// What a text is read as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Read {
    /// An address, handed on as the very text.
    Address,
    /// A path, handed on as the very text.
    Folder,
    /// An app's name, without the spaces around it.
    App,
    /// Refused with `invalid_command`: nothing is handed on.
    Invalid,
    /// Refused with `unsupported`: nothing is handed on.
    Unsupported,
}

use Read::{Address, App, Folder, Invalid, Unsupported};

/// The schemes the table's rules list.
const LISTED: [&str; 10] = [
    "https",
    "mailto",
    "ab",
    "search-ms",
    "view-source",
    "ssh",
    "ms-msdt",
    "javascript",
    "con",
    "cmd.exe",
];

/// The rules of the table: an address in a scheme of `LISTED` may open
/// unasked.
pub(crate) fn rules() -> RiskRules {
    RiskRules::new(&[], &[], &LISTED.map(str::to_owned)).unwrap()
}

/// Each text, what it is read as, and whether the gate asks about it under
/// `rules`. The gate asks about every text that is refused, and in a
/// session the refusal comes first, so nobody is asked.
pub(crate) const TABLE: &[(&str, Read, bool)] = &[
    // The three a verifier found opening unasked, and their kin.
    (r"https:\..\Windows", Invalid, true),
    (r"https:C:\Windows", Invalid, true),
    (r"ab:\Windows", Invalid, true),
    ("https:/../Windows", Invalid, true),
    ("https:C:/Windows", Invalid, true),
    ("ab:/Windows", Invalid, true),
    ("ab:C:/Windows", Invalid, true),
    ("ab:///Windows", Invalid, true),
    // In any letter case.
    (r"HtTpS:\..\Windows", Invalid, true),
    (r"HTTPS:C:\Windows", Invalid, true),
    (r"AB:\Windows", Invalid, true),
    // With bytes written as `%` and two hex digits.
    ("https:%5C..%5CWindows", Invalid, true),
    ("https:%2F%2Fexample.com", Invalid, true),
    ("https://%2e%2e/Windows", Invalid, true),
    ("https://example.com%5Cx", Invalid, true),
    ("https://example.com/%zz", Invalid, true),
    ("https://example.com/100%", Invalid, true),
    ("https%3A//example.com", Folder, true),
    // A scheme that takes a host, without `//` and a host.
    ("https:/host", Invalid, true),
    ("https:host", Invalid, true),
    ("https:///x", Invalid, true),
    ("https://", Invalid, true),
    ("https:", Invalid, true),
    ("https://?x", Invalid, true),
    ("https://#x", Invalid, true),
    (r"https://host\path", Invalid, true),
    ("HTTPS:host", Invalid, true),
    ("HtTp:host", Invalid, true),
    ("ftp:host", Invalid, true),
    ("ws:host", Invalid, true),
    ("wss:host", Invalid, true),
    ("mailto:", Invalid, true),
    // A host that is someone's name and password, dots, or a drive.
    ("https://user@host", Invalid, true),
    ("https://user:pw@host", Invalid, true),
    ("https://example.com@evil.example", Invalid, true),
    ("https://.", Invalid, true),
    ("https://..", Invalid, true),
    ("https://../Windows", Invalid, true),
    ("https://.../x", Invalid, true),
    ("https://a..b", Invalid, true),
    ("https://C:/Windows", Invalid, true),
    ("https://host:/x", Invalid, true),
    ("https://host:99999", Invalid, true),
    ("https://host:80x", Invalid, true),
    ("https://host:+80", Invalid, true),
    // A host in brackets that is no IPv6 address.
    ("https://[..]/Windows", Invalid, true),
    ("https://[.]", Invalid, true),
    ("https://[:]", Invalid, true),
    ("https://[]", Invalid, true),
    ("https://[:::]", Invalid, true),
    ("https://[example.com]", Invalid, true),
    ("https://[::g]", Invalid, true),
    ("https://[1::2::3]", Invalid, true),
    ("https://[1:2:3:4:5:6:7]", Invalid, true),
    ("https://[1:2:3:4:5:6:7:8:9]", Invalid, true),
    ("https://[1:2:3:4:5:6:7::8]", Invalid, true),
    ("https://[12345::]", Invalid, true),
    ("https://[1.2.3.4]", Invalid, true),
    ("https://[::1.2.3]", Invalid, true),
    ("https://[::1.2.3.256]", Invalid, true),
    ("https://[::1.2.3.4:5]", Invalid, true),
    ("https://[::1]x", Invalid, true),
    // And one that is.
    ("https://[::1]", Address, false),
    ("https://[::1]:8080", Address, false),
    ("https://[::]", Address, false),
    ("https://[2001:db8::1]/x", Address, false),
    ("https://[1:2:3:4:5:6:7:8]", Address, false),
    ("https://[::ffff:192.0.2.1]", Address, false),
    ("https://[1:2:3:4:5:6:192.0.2.1]", Address, false),
    // Space, and characters that show as nothing or reorder the line.
    (" https://example.com", Folder, true),
    ("https://example.com ", Invalid, true),
    ("https://example.com/a b", Invalid, true),
    ("https://exa\tmple.com", Invalid, true),
    ("https://example.com/\r\nx", Invalid, true),
    ("https://exa\u{200b}mple.com", Invalid, true),
    ("https://example.com/\u{200b}", Invalid, true),
    ("https://example.com/\u{202e}", Invalid, true),
    ("https://example.com/\u{a0}", Invalid, true),
    ("mailto:sam\u{feff}@example.com", Invalid, true),
    // Characters a URL leaves out.
    ("https://example.com/\"", Invalid, true),
    ("https://example.com/a|b", Invalid, true),
    ("https://example.com/<a>", Invalid, true),
    ("https://example.com/a^b", Invalid, true),
    ("https://example.com/a`b", Invalid, true),
    ("https://example.com/{a}", Invalid, true),
    // A thing on this computer, by a scheme.
    ("file:///C:/Windows", Unsupported, true),
    (r"FILE:C:\Windows", Unsupported, true),
    ("file://server/share", Unsupported, true),
    ("file:", Unsupported, true),
    ("shell:startup", Unsupported, true),
    // Paths: one letter before a colon is a drive.
    (r"C:\Windows", Folder, true),
    ("C:/Windows", Folder, true),
    ("c:", Folder, true),
    (r"\\server\share", Folder, true),
    ("/home/sam", Folder, true),
    (r".\here", Folder, true),
    (r" C:\Users\Sam ", Folder, true),
    // App names. One with a colon in it was asked about, and still is.
    ("Notepad", App, false),
    ("  Visual Studio Code ", App, false),
    ("Halo : Reach", App, true),
    ("3D: Viewer", App, true),
    ("Paint.NET", App, true),
    ("Halo: Reach", Invalid, true),
    // Addresses in an allowed scheme, which open unasked.
    ("https://example.com", Address, false),
    ("https://example.com/a?b=c#d", Address, false),
    ("https://example.com?x", Address, false),
    ("https://example.com#x", Address, false),
    ("HTTPS://Example.COM/", Address, false),
    ("https://example.com:8443/x", Address, false),
    ("https://example.com./", Address, false),
    ("https://sub.example.co.uk/a/../b", Address, false),
    ("https://127.0.0.1:8080/", Address, false),
    ("https://[::1]:8080/", Address, false),
    ("https://my_host/", Address, false),
    ("https://xn--bcher-kva.example/", Address, false),
    ("https://بغداد.example/طريق", Address, false),
    ("https://example.com/?q=a%20b&filter[x]=1", Address, false),
    ("https://example.com/%5C..%5CWindows", Address, false),
    ("mailto:sam@example.com", Address, false),
    ("mailto:sam@example.com?subject=hi", Address, false),
    ("MailTo:sam@example.com", Address, false),
    ("mailto:sam.b+tag_1-x@mail.example.com", Address, false),
    ("ab://host/x", Address, false),
    // Addresses in a listed scheme that name no host, which are asked
    // about: only the scheme's app can say what the rest is.
    ("ab:thing", Address, true),
    ("ab:%5CWindows", Address, true),
    ("ab:../../Windows", Address, true),
    ("ab:..", Address, true),
    ("ab:%2FWindows", Address, true),
    ("ab:%43:/Windows", Address, true),
    ("ab:C%3A%5CWindows", Address, true),
    ("ab:\u{ff23}:/Windows", Address, true),
    ("ab:\u{ff3c}Windows", Address, true),
    ("ab:thing:stream", Address, true),
    ("ab::$DATA", Address, true),
    ("ab:CON", Address, true),
    ("ab:calc.exe", Address, true),
    ("ab:--flag", Address, true),
    ("ab:thing&calc", Address, true),
    (
        "search-ms:query=x&crumb=location:%5C%5Cattacker%5Cshare",
        Address,
        true,
    ),
    ("view-source:file:///C:/Windows/win.ini", Address, true),
    ("ssh:-oProxyCommand=calc", Address, true),
    ("ms-msdt:-id%20PCWDiagnostic", Address, true),
    ("javascript:alert(1)", Address, true),
    ("con:x", Address, true),
    ("cmd.exe:x", Address, true),
    // `mailto:` and more or less than one mailbox.
    ("mailto:sam", Address, true),
    ("mailto:@example.com", Address, true),
    ("mailto:sam@", Address, true),
    ("mailto:sam@@example.com", Address, true),
    ("mailto:sam@example.com,kim@example.com", Address, true),
    ("mailto:s%61m@example.com", Address, true),
    ("mailto:sam@example.com:25", Address, true),
    ("mailto:sam@example..com", Address, true),
    ("mailto:sam@example.com#x", Address, true),
    ("mailto:sam@example.com?body=[x]", Address, true),
    ("mailto:?to=sam@example.com", Address, true),
    ("mailto:-oProxyCommand=calc", Address, true),
    // Addresses in another scheme, which are asked about.
    ("http://example.com", Address, true),
    ("ftp://example.com/x", Address, true),
    ("ms-settings:display", Address, true),
    ("tel:+123", Address, true),
    ("Halo:Reach", Address, true),
    // A listed scheme is the whole of a scheme, and no start of one.
    ("abc://host/x", Address, true),
    ("httpsx://example.com", Address, true),
    ("mailtox:sam@example.com", Address, true),
    // A letter and a colon after the scheme are a drive where a path
    // follows them or nothing does, and part of a name anywhere else.
    ("urn:a:b", Address, true),
    ("spotify:t:abc", Address, true),
    ("ab:c:d", Address, true),
    ("ab:C:", Invalid, true),
    ("ab:C:?x", Invalid, true),
    ("ab:C:#x", Invalid, true),
    // Valid addresses the reading refuses all the same, which no yes
    // opens: PLAN.md lists them under its open questions.
    ("ssh://user@host", Invalid, true),
    ("sftp://sam@host/", Invalid, true),
    ("git+ssh://git@github.com/x/y", Invalid, true),
    ("msteams:/l/meetup-join/19:meeting_x", Invalid, true),
    ("ms-word:ofe|u|https://example.com/a.docx", Invalid, true),
    ("onenote:///C:/notes/a.one", Invalid, true),
    ("ldap:///o=x", Invalid, true),
    ("mongodb://h1,h2/db", Invalid, true),
    ("https://%65xample.com", Invalid, true),
];

/// What `OpenTarget::of` makes of `text`, and the text it hands on.
fn read(text: &str) -> (Read, Option<String>) {
    match OpenTarget::of(text) {
        Ok(OpenTarget::Address(address)) => (Address, Some(address)),
        Ok(OpenTarget::Folder(path)) => (Folder, Some(path)),
        Ok(OpenTarget::App(name)) => (App, Some(name)),
        Err(error) if error.code == ErrorCode::Unsupported => (Unsupported, None),
        Err(error) => {
            assert_eq!(error.code, ErrorCode::InvalidCommand, "{text:?}");
            (Invalid, None)
        }
    }
}

fn asks(text: &str) -> bool {
    let command = Command::Open {
        what: text.to_owned(),
    };
    matches!(check(&command, None, None, &rules()), Decision::Confirm(_))
}

#[test]
fn every_text_is_read_as_the_table_says_and_handed_on_as_it_was_judged() {
    let mut wrong = Vec::new();
    for (text, kind, _) in TABLE {
        let (found, handed) = read(text);
        let whole = match kind {
            Address | Folder => Some((*text).to_owned()),
            App => Some(text.trim().to_owned()),
            Invalid | Unsupported => None,
        };
        if (found, &handed) != (*kind, &whole) {
            wrong.push(format!("{text:?} is {found:?} {handed:?}, not {kind:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn the_gate_asks_as_the_table_says() {
    let mut wrong = Vec::new();
    for (text, _, asked) in TABLE {
        if asks(text) != *asked {
            wrong.push(format!("{text:?}: asks is {}, not {asked}", !asked));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn the_gate_lets_through_unasked_only_what_is_read_as_an_address_or_an_app() {
    for (text, ..) in TABLE {
        let (found, _) = read(text);
        assert!(
            asks(text) || matches!(found, Address | App),
            "{text:?} is {found:?} and opens unasked"
        );
    }
}

#[test]
fn a_bad_port_is_said_to_be_the_port_and_a_bad_host_the_host() {
    let message = |text: &str| OpenTarget::of(text).unwrap_err().message;
    for text in [
        "https://host:99999",
        "https://host:80x",
        "https://host:/x",
        "https://host:+80",
        "https://[::1]:",
    ] {
        let message = message(text);
        assert!(message.contains("a port, a number from 0 to 65535"));
        assert!(!message.contains("`@`"), "{message}");
    }
    for text in ["https://user@host", "https://user:pw@host", "https://..:80"] {
        let message = message(text);
        assert!(message.contains("with no `@` in it"), "{message}");
        assert!(!message.contains("65535"), "{message}");
    }
}

#[test]
fn a_refusal_says_what_an_address_looks_like_and_shows_what_hides() {
    let error = OpenTarget::of("https:\\..\\Win\u{200b}dows").unwrap_err();
    assert_eq!(error.code, ErrorCode::InvalidCommand);
    for part in ["https://example.com", "mailto:sam@example.com", "\\u{200b}"] {
        assert!(error.message.contains(part), "{}", error.message);
    }
}
