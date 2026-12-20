//! `open` of an address on the agent's own desktop: a web address goes to
//! the platform as the safety gate lets it, and no other address does.

use super::Session;
use super::fixtures::{SCROLL, batch};
use crate::config::{Actions, Limits, Safety};
use crate::desktop::Desktop;
use crate::error::ErrorCode;
use crate::modes::Mode;
use crate::platform::fake::FakePlatform;
use crate::platform::{Answer, OpenTarget};
use crate::safety::RiskRules;

/// Runs `open "what"` in a background session on the agent's own desktop
/// whose gate lets the schemes `allowed` open unasked, with `answer`
/// waiting for a question. Gives the platform and the code the line
/// stopped with.
fn open(what: &str, allowed: &[&str], answer: Option<Answer>) -> (FakePlatform, Option<ErrorCode>) {
    let allowed: Vec<String> = allowed.iter().map(|&scheme| scheme.to_owned()).collect();
    let rules = RiskRules::new(&[], &[], &allowed).expect("the schemes are schemes");
    let actions = Actions {
        scroll_amount: SCROLL,
    };
    let mut session = Session::unbound(Mode::Background, rules, Limits::default(), actions)
        .with_pause(|_| {})
        .with_confirmation(&Safety::default())
        .on_desktop(Desktop::Own)
        .expect("background mode takes the desktop");
    let mut fake = FakePlatform::new();
    if let Some(answer) = answer {
        fake.answer(answer);
    }
    let line = batch(&format!("open \"{what}\""));
    let stopped = session.run(&mut fake, 0, &line).unwrap().stopped;
    (fake, stopped.map(|stop| stop.error.code))
}

fn address(text: &str) -> OpenTarget {
    OpenTarget::Address(text.to_owned())
}

#[test]
fn a_web_address_of_an_allowed_scheme_reaches_the_platform_unasked() {
    for what in [
        "https://example.com/",
        "http://example.com/page?q=1#top",
        "HTTPS://Example.com",
    ] {
        let (fake, stopped) = open(what, &["http", "https"], None);
        assert_eq!(stopped, None, "{what}");
        assert_eq!(fake.opened(), [address(what)], "{what}");
        assert!(fake.asked().is_empty(), "{what}: the person was asked");
    }
}

/// `safety.open_schemes` judges it there as anywhere: a scheme the file
/// does not allow waits for the person, whose yes opens it and whose no,
/// or silence, does not.
#[test]
fn a_web_address_of_a_scheme_the_file_does_not_allow_waits_for_the_person() {
    let what = "https://example.com/";
    for allowed in [&[][..], &["http"][..]] {
        let (fake, stopped) = open(what, allowed, Some(Answer::Yes));
        assert_eq!(stopped, None, "{allowed:?}");
        assert_eq!(fake.opened(), [address(what)], "{allowed:?}");
        assert_eq!(fake.asked().len(), 1, "{allowed:?}");

        for answer in [Some(Answer::No), None] {
            let (fake, stopped) = open(what, allowed, answer);
            assert_eq!(stopped, Some(ErrorCode::NeedsConfirm), "{allowed:?}");
            assert!(fake.opened().is_empty(), "{allowed:?}: {answer:?}");
        }
    }
}

/// An address a browser does not show itself leaves it for an app of the
/// person's, so it stops before the gate: allowing its scheme opens it no
/// more than a waiting yes does, and nobody is asked.
#[test]
fn an_address_that_is_no_web_address_is_refused_there_before_anybody_is_asked() {
    for what in [
        "mailto:sam@example.com",
        "ftp://example.com/file",
        "ws://example.com/",
        "ms-settings:display",
        "tel:+15550100",
        "httpx://example.com/",
        "http:example.com",
    ] {
        let allowed = ["mailto", "ftp", "ws", "ms-settings", "tel", "httpx", "http"];
        let (fake, stopped) = open(what, &allowed, Some(Answer::Yes));
        assert!(fake.opened().is_empty(), "{what}");
        assert!(fake.asked().is_empty(), "{what}: the person was asked");
        let code = stopped.unwrap_or_else(|| panic!("{what} was opened"));
        let refused = matches!(code, ErrorCode::Unsupported | ErrorCode::InvalidCommand);
        assert!(refused, "{what}: {code:?}");
    }
}

/// What `open` refuses everywhere is refused there too, a yes or not.
#[test]
fn a_file_or_shell_address_stays_refused_there() {
    for what in [
        "file:///C:/Users/me/page.html",
        "FILE://host/share/page.html",
        "shell:AppsFolder",
    ] {
        let (fake, stopped) = open(what, &["file", "shell", "https"], Some(Answer::Yes));
        assert_eq!(stopped, Some(ErrorCode::Unsupported), "{what}");
        assert!(
            fake.opened().is_empty() && fake.asked().is_empty(),
            "{what}"
        );
    }
}

#[test]
fn only_an_address_that_names_a_host_over_http_or_https_is_a_browsers() {
    for (what, shown) in [
        ("https://example.com/", true),
        ("http://127.0.0.1:8080/", true),
        ("Http://example.com", true),
        ("mailto:sam@example.com", false),
        ("ftp://example.com/", false),
        ("https-x://example.com/", false),
        ("data:text/html,hi", false),
        ("javascript:alert(1)", false),
        ("C:/Users", false),
        ("Notepad", false),
    ] {
        let target = OpenTarget::of(what).unwrap_or_else(|error| panic!("{what}: {error}"));
        assert_eq!(target.shown_by_a_browser(), shown, "{what}");
    }
}
