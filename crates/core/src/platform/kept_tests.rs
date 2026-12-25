//! A platform that keeps apps from the agent, over a scripted one.

use std::time::{Duration, Instant};

use super::fake::FakePlatform;
use super::{
    Answer, App, CaptureTarget, Captured, ElementAction, ElementHandle, InputEvent, OpenTarget,
    Platform, RawElement, Window, WindowHandle, keep,
};
use crate::actions::Key;
use crate::config::{Apps, Config};
use crate::error::{Error, ErrorCode};
use crate::perception::{Bounds, Role};

fn window(handle: u64, app: &str) -> Window {
    let (app, title) = (app.to_owned(), format!("{app} window"));
    let bounds = Bounds {
        x: 0,
        y: 0,
        width: 80,
        height: 60,
    };
    Window {
        handle: WindowHandle(handle),
        app,
        title,
        bounds,
        focused: false,
    }
}

fn tree(handle: u64) -> RawElement {
    RawElement::new(ElementHandle(handle), Role::Window, "a window")
}

fn apps(hidden: &[&str], only: &str) -> Apps {
    Apps {
        hidden: hidden.iter().map(|name| (*name).to_owned()).collect(),
        only: only.to_owned(),
    }
}

/// Windows of a mail app (1), a bank's app (2) and one the system will not
/// name (3).
fn desktop() -> FakePlatform {
    let mut fake = FakePlatform::new();
    let named = [(1, "mail"), (2, "bank"), (3, "")];
    for (handle, app) in named {
        fake.set_window(window(handle, app), tree(handle));
        let pixel = Captured {
            bounds: window(handle, app).bounds,
            width: 1,
            height: 1,
            rgb: vec![0; 3],
        };
        fake.set_picture(CaptureTarget::Window(WindowHandle(handle)), pixel.clone());
        fake.set_picture(CaptureTarget::Display(1), pixel);
    }
    let app = |(pid, name): (u64, &str)| App {
        name: name.to_owned(),
        pid: pid as u32,
        windows: 1,
    };
    fake.set_apps(named.map(app).to_vec());
    fake.set_installed(&["Mail", "Bank"]);
    fake
}

fn listed(platform: &mut dyn Platform) -> (Vec<u64>, Vec<String>) {
    let windows = platform.windows().unwrap();
    let apps = platform.apps().unwrap();
    (
        windows.iter().map(|window| window.handle.0).collect(),
        apps.into_iter().map(|app| app.name).collect(),
    )
}

#[test]
fn an_app_that_is_kept_out_is_in_no_listing() {
    let all = |apps: &Apps| listed(keep(Box::new(desktop()), apps).as_mut());
    let names = |names: &[&str]| Vec::from_iter(names.iter().map(|name| (*name).to_owned()));
    assert_eq!(
        all(&Apps::default()),
        (vec![1, 2, 3], names(&["mail", "bank", ""]))
    );
    // One with no name may be the one that is kept out.
    assert_eq!(all(&apps(&["Bank.exe"], "")), (vec![1], names(&["mail"])));
    assert_eq!(all(&apps(&[], " BANK")), (vec![2], names(&["bank"])));
    assert_eq!(all(&apps(&["other"], "mail")), (vec![1], names(&["mail"])));
}

#[test]
fn a_number_that_a_kept_out_window_has_now_names_nothing() {
    let mut platform = keep(Box::new(desktop()), &apps(&["bank"], ""));
    platform.windows().unwrap();
    let bank = WindowHandle(2);
    let gone = |error: Error| error.code == ErrorCode::StaleRef;
    assert!(platform.snapshot(bank).is_err_and(gone));
    assert!(platform.glance(bank).is_err_and(gone));
    assert!(platform.focused(bank).is_err_and(gone));
    assert!(platform.window(bank, None).is_err_and(gone));
    assert!(platform.shows_at(bank, 1, 1).is_err_and(gone));
    assert!(platform.element_at(bank, 1, 1).is_err_and(gone));
    assert!(platform.said_at(bank, 1, 1).is_err_and(gone));
    assert!(platform.menu(bank).is_err_and(gone));
    assert!(platform.owned(bank).is_err_and(gone));
    assert!(platform.close(bank).is_err_and(gone));
    assert!(platform.file_dialog(bank, None).is_err_and(gone));
    let named = platform.file_dialog(bank, Some("/home/sam/letter.txt"));
    assert!(named.is_err_and(gone));
    let picture = platform.capture(CaptureTarget::Window(bank));
    assert!(picture.is_err_and(gone));
    assert!(platform.snapshot(WindowHandle(1)).is_ok());
    let picture = platform.capture(CaptureTarget::Window(WindowHandle(1)));
    assert!(picture.is_ok());
    assert!(platform.close(WindowHandle(1)).is_ok());
}

#[test]
fn no_picture_of_a_display_is_taken_while_an_app_is_kept_out() {
    let picture = |apps: &Apps| {
        let mut platform = keep(Box::new(desktop()), apps);
        platform.capture(CaptureTarget::Display(1))
    };
    assert!(picture(&Apps::default()).is_ok());
    for kept in [apps(&["bank"], ""), apps(&[], "mail")] {
        let error = picture(&kept).unwrap_err();
        assert_eq!(error.code, ErrorCode::Refused);
        assert!(!error.message.contains("bank"), "{error}");
    }
}

#[test]
fn open_refuses_a_hidden_app_by_its_name() {
    let mut platform = keep(Box::new(desktop()), &apps(&["bank"], ""));
    let app = |name: &str| OpenTarget::App(name.to_owned());
    let refused = platform.open(&app("Bank"), 9).unwrap_err();
    assert_eq!(refused.code, ErrorCode::Refused);
    assert!(refused.message.contains("apps.hidden"), "{refused}");
    platform.open(&app("Mail"), 9).unwrap();
}

/// What `open` starts goes by the name in the list of apps and by that of its
/// program: either hides it, and either is the one of `only`.
#[test]
fn an_app_goes_by_all_of_its_names() {
    let names = ["Google Chrome", "chrome.exe"];
    assert!(Apps::default().opens(&names));
    assert!(!apps(&["chrome"], "").opens(&names));
    assert!(!apps(&["google chrome"], "").opens(&names));
    assert!(apps(&["chromium"], "").opens(&names));
    assert!(apps(&[], "CHROME").opens(&names));
    assert!(!apps(&[], "mail").opens(&names));
    let said = apps(&[], "mail").kept_out("Google Chrome").message;
    assert!(
        said.contains("`Google Chrome`") && said.contains("`mail` only"),
        "{said}"
    );
}

#[test]
fn a_file_that_names_no_app_is_refused_by_the_name_of_the_setting() {
    let read = |text: &str| Config::from_toml(&format!("[apps]\n{text}"));
    let config = read("hidden = ['KeePassXC', 'signal']\nonly = 'mail'").unwrap();
    assert_eq!(config.apps, apps(&["KeePassXC", "signal"], "mail"));
    for (text, setting) in [
        ("hidden = ['']", "apps.hidden"),
        ("hidden = ['mail', ' .exe ']", "apps.hidden"),
        ("only = ' '", "apps.only"),
        ("hidden = ['Mail.exe']\nonly = 'mail'", "apps.only"),
        ("hide = ['mail']", "hidden"),
    ] {
        let error = read(text).expect_err(text);
        assert_eq!(error.code, ErrorCode::InvalidConfig, "{text}");
        assert!(error.message.contains(setting), "{text}: {error}");
    }
}

/// A window of the session, 1, while another has the keyboard. The rest is
/// the scripted desktop.
struct Elsewhere(FakePlatform, u64);

impl Platform for Elsewhere {
    crate::lacks!(capture, apps, displays, open, person_input);

    fn windows(&mut self) -> Result<Vec<Window>, Error> {
        self.0.windows()
    }

    fn owned(&mut self, window: WindowHandle) -> Result<Vec<WindowHandle>, Error> {
        self.0.owned(window)
    }

    fn keyboard_in(&mut self, _: WindowHandle) -> Result<WindowHandle, Error> {
        Ok(WindowHandle(self.1))
    }

    fn snapshot(&mut self, window: WindowHandle) -> Result<RawElement, Error> {
        self.0.snapshot(window)
    }

    fn focused(&mut self, _: WindowHandle) -> Result<Option<RawElement>, Error> {
        Ok(Some(tree(self.1)))
    }

    fn element(&mut self, element: ElementHandle) -> Result<RawElement, Error> {
        self.0.element(element)
    }

    fn act(&mut self, element: ElementHandle, action: &ElementAction) -> Result<(), Error> {
        self.0.act(element, action)
    }

    fn input(&mut self, event: &InputEvent) -> Result<(), Error> {
        self.0.input(event)
    }

    fn confirm(&mut self, question: &str, wait: Duration) -> Result<Answer, Error> {
        self.0.confirm(question, wait)
    }

    fn presses(&mut self, key: Key) -> Result<Vec<Instant>, Error> {
        self.0.presses(key)
    }
}

#[test]
fn a_kept_out_app_that_has_the_keyboard_is_neither_read_nor_typed_into() {
    let mail = WindowHandle(1);
    let keyboard = |of: u64, apps: &Apps| {
        let mut fake = desktop();
        fake.set_window(window(4, "notes"), tree(4));
        fake.set_owned(mail, window(5, "mail"), tree(5));
        let mut platform = keep(Box::new(Elsewhere(fake, of)), apps);
        let focused = platform.focused(mail);
        let typed_in = platform.keyboard_in(mail);
        assert_eq!(focused.is_ok(), typed_in.is_ok(), "{of}");
        typed_in.map_err(|error| error.code)
    };
    let hidden = apps(&["bank"], "");
    // Itself, a dialog of it, and a window of an app that is shown.
    for of in [1, 5, 4] {
        assert_eq!(keyboard(of, &hidden), Ok(WindowHandle(of)));
    }
    // A hidden one, one with no name, and one that no listing has.
    for of in [2, 3, 77] {
        assert_eq!(keyboard(of, &hidden), Err(ErrorCode::Refused), "{of}");
        assert_eq!(keyboard(of, &Apps::default()), Ok(WindowHandle(of)));
    }
    assert_eq!(keyboard(4, &apps(&[], "mail")), Err(ErrorCode::Refused));
}

/// One that is not passed on would answer as its body in the trait does, and
/// no compiler says so.
#[test]
fn every_method_of_a_platform_is_passed_on() {
    let methods = |source: &'static str| {
        let named = source.lines().filter_map(|line| {
            let (name, _) = line.strip_prefix("    fn ")?.split_once('(')?;
            Some(name)
        });
        named.collect::<Vec<_>>()
    };
    let passed = methods(include_str!("kept.rs"));
    let all = methods(include_str!("interface.rs"));
    assert!(all.len() > 30, "{all:?}");
    let left: Vec<_> = all.iter().filter(|name| !passed.contains(name)).collect();
    assert!(left.is_empty(), "not passed on by `kept.rs`: {left:?}");
}
