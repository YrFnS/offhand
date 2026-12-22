//! What the browser of the agent's own desktop is started with, which
//! address it is given, which program is one, and when it is started beside
//! one that runs elsewhere. Nothing here starts a browser.

use std::path::Path;

use offhand_core::config::{Browser, SIGNED_OUT};
use offhand_core::error::{Error, ErrorCode};

use super::browser::{
    BROWSERS, Instances, apart, arguments, first_program, is_browser, known, web_address,
};
use crate::own_open::Entry;

#[test]
fn only_a_web_address_is_given_to_the_browser() {
    for address in ["https://example.com/", "http://example.com/a?b=c#d"] {
        assert_eq!(web_address(address), Ok(address.to_owned()));
    }
    for (other, code) in [
        ("mailto:sam@example.com", ErrorCode::Unsupported),
        ("ftp://example.com/", ErrorCode::Unsupported),
        ("ms-settings:display", ErrorCode::Unsupported),
        ("file:///C:/Users/me/page.html", ErrorCode::Unsupported),
        ("shell:AppsFolder", ErrorCode::Unsupported),
        (r"C:\Users", ErrorCode::Unsupported),
        ("Notepad", ErrorCode::Unsupported),
        // What could add an argument to the command line is no address.
        (
            "https://example.com/ --user-data-dir=C:/x",
            ErrorCode::InvalidCommand,
        ),
        (
            "https://example.com/\" --no-sandbox",
            ErrorCode::InvalidCommand,
        ),
        ("https://exam ple.com/", ErrorCode::InvalidCommand),
    ] {
        let refused = web_address(other).expect_err(other);
        assert_eq!(refused.code, code, "{other}: {refused}");
    }
}

#[test]
fn the_command_line_is_the_folder_offhands_flags_the_files_and_then_the_address() {
    let settings = Browser {
        flags: vec!["--lang=en-US".to_owned()],
        ..Browser::default()
    };
    let folder = Path::new(r"C:\Users\Sam Doe\AppData\Local\offhand\browser");
    let address = Some("https://example.com/?a=1&b=2");
    let line = arguments(folder, settings.flags(), address);
    assert_eq!(
        line,
        "--user-data-dir=\"C:\\Users\\Sam Doe\\AppData\\Local\\offhand\\browser\" \
         --no-first-run \
         --disable-features=msImplicitSignin,msEdgeOnRampImport,CalculateNativeWinOcclusion,msEdgeTranslate \
         --disable-sync --disable-extensions --hide-crash-restore-bubble --lang=en-US \
         -- https://example.com/?a=1&b=2"
    );
    // One switch names every feature that is off: a browser reads the last.
    assert_eq!(line.matches("--disable-features").count(), 1);
    // The flags that keep the profile signed out are there with no setting.
    let plain = arguments(folder, Browser::default().flags(), None);
    // A browser opened by its name is given the same and no address.
    assert!(plain.ends_with("--hide-crash-restore-bubble"), "{plain}");
    assert!(
        SIGNED_OUT.iter().all(|flag| plain.contains(flag)),
        "{plain}"
    );
    // A `\` at the folder's end would take the closing quote for its own.
    let slashed = arguments(
        Path::new("C:\\profile\\"),
        [].into_iter(),
        Some("http://a.example"),
    );
    assert_eq!(
        slashed,
        "--user-data-dir=\"C:\\profile\" -- http://a.example"
    );
}

#[test]
fn the_browser_is_the_first_named_app_that_is_a_classic_one_here() {
    let read = |name: &str| -> Result<Entry, Error> {
        let program = |path: &str| Entry {
            target: Some(path.to_owned()),
            // A Start menu entry's own arguments are not the browser's.
            arguments: Some("--profile-directory=Default".to_owned()),
            ..Entry::default()
        };
        match name {
            "Packaged" => Ok(Entry {
                package: Some("Browser_1.0.0.0_x64__8wekyb3d8bbwe".to_owned()),
                ..Entry::default()
            }),
            "A page" => Ok(program(r"C:\Program Files\Browser\readme.html")),
            "Second" => Ok(program(r"C:\Program Files\Second\second.exe")),
            "Third" => Ok(program(r"C:\Program Files\Third\third.exe")),
            _ => Err(Error::new(
                ErrorCode::InvalidCommand,
                "no app is called that",
            )),
        }
    };
    let wanted = |names: &[&str]| -> Vec<String> { names.iter().map(|&n| n.to_owned()).collect() };
    let all = wanted(&["Missing", "Packaged", "A page", "Second", "Third"]);
    let found = first_program(&all, read);
    assert_eq!(found, Ok(r"C:\Program Files\Second\second.exe".to_owned()));

    for none in [wanted(&["Missing", "Packaged", "A page"]), wanted(&[])] {
        let refused = first_program(&none, read).expect_err("none is a classic app");
        assert_eq!(refused.code, ErrorCode::Unsupported);
        assert!(refused.message.contains("browser.apps"), "{refused}");
        assert!(refused.message.contains("nothing was opened"), "{refused}");
    }
}

/// The refusal of a program that already runs elsewhere is lifted only for
/// one that shows it keeps an instance apart for each profile folder, and
/// only while none of those is on offhand's folder.
#[test]
fn a_browser_that_runs_elsewhere_is_joined_only_when_it_keeps_its_folders_apart() {
    let program = r"C:\Program Files\Browser\browser.exe";
    let apart_from = |per_folder, on_ours| {
        apart(
            program,
            Instances {
                per_folder,
                on_ours,
            },
        )
    };
    assert_eq!(apart_from(true, false), Ok(()));
    for (per_folder, on_ours, why) in [
        (
            false,
            false,
            "does not show that it keeps an instance apart",
        ),
        (false, true, "does not show that it keeps an instance apart"),
        (true, true, "runs on offhand's own profile folder"),
    ] {
        let refused = apart_from(per_folder, on_ours).expect_err("it is not started");
        assert_eq!(refused.code, ErrorCode::Refused);
        let said = &refused.message;
        assert!(said.contains(why), "{said}");
        assert!(said.contains("already running outside the agent's own desktop"));
        assert!(said.ends_with("nothing was started"), "{said}");
    }
}

/// The look at the person's desktop for a browser's one-instance windows:
/// no process is asked about, and no window is named for this folder.
#[test]
fn no_process_and_a_folder_no_browser_runs_on_show_nothing() {
    let folder = Path::new(r"C:\nowhere\offhand-no-such-profile-folder");
    let seen = super::browser::instances(&[], folder);
    assert_eq!(
        seen,
        Instances {
            per_folder: false,
            on_ours: false
        }
    );
}

/// Any app that embeds Chromium answers on the window a browser's
/// one-instance rule uses, and the config file is the agent's to write: a
/// program is a browser by a list in the code and by nothing a file says.
#[test]
fn only_a_program_on_the_list_in_the_code_is_started_as_a_browser() {
    for program in [
        r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
        "C:/Program Files (x86)/Microsoft/Edge/Application/MSEDGE.EXE",
    ] {
        assert!(is_browser(program), "{program}");
        assert_eq!(known(program), Ok(()));
    }
    for program in [
        r"C:\Users\me\AppData\Local\Programs\Chat\chat.exe",
        r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge_proxy.exe",
        r"C:\Windows\System32\notepad.exe",
        // Chromium-family, and not seen to keep both rules yet.
        r"C:\Program Files\Google\Chrome\Application\chrome.exe",
        "C:/Program Files/BraveSoftware/Brave-Browser/Application/brave.exe",
        r"C:\tools\msedge.exe.cmd",
        r"C:\tools\not-msedge.exe",
        "",
    ] {
        assert!(!is_browser(program), "{program}");
        let refused = known(program).expect_err("it is started with no profile");
        assert_eq!(refused.code, ErrorCode::Refused, "{refused}");
        let said = &refused.message;
        assert!(BROWSERS.iter().all(|name| said.contains(name)), "{said}");
        assert!(said.contains("browser.apps"), "{said}");
        assert!(said.ends_with("nothing was started"), "{said}");
    }
}
