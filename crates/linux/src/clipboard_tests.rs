//! The clipboard on a real X server, with an app and a clipboard manager that
//! the test plays. `window_control_tests` runs this, on a display that nobody
//! uses.

use std::thread;
use std::time::Duration;

use offhand_core::error::ErrorCode;
use offhand_core::platform::{Clipboard, Held};
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{
    ConnectionExt as _, EventMask, SELECTION_NOTIFY_EVENT, SelectionNotifyEvent,
};
use x11rb::wrapper::ConnectionExt as _;

use crate::clipboard::asks::Asker;
use crate::clipboard::serves::Server;
use crate::clipboard::{Form, LinuxClipboard};
use crate::platform_tests::PATIENCE;

const MOST: usize = 1024 * 1024;

fn asker() -> Asker {
    Asker::open(PATIENCE).expect("an X server answers at DISPLAY")
}

/// An app of the person's that holds "theirs" and a picture.
fn persons_app() -> (Server, Vec<Form>) {
    let asker = asker();
    let picture = asker.desktop.conn().intern_atom(false, b"image/png");
    let picture = picture.expect("asked").reply().expect("an atom").atom;
    let mut forms = asker.forms_of("theirs");
    forms.push(Form {
        target: picture,
        kind: picture,
        unit: 8,
        bytes: (0..=255).cycle().take(300_000).collect(),
    });
    let app = Server::start(forms.clone(), false, PATIENCE).expect("the app owns it");
    (app, forms)
}

/// A clipboard manager: it takes over what an app that ends asks it to.
fn manager() -> thread::JoinHandle<Server> {
    let asker = asker();
    let conn = asker.desktop.conn();
    let (window, manager) = (asker.window, asker.atoms.CLIPBOARD_MANAGER);
    let owned = conn.set_selection_owner(window, manager, x11rb::CURRENT_TIME);
    owned.expect("asked").check().expect("it is the manager");
    thread::spawn(move || {
        let conn = asker.desktop.conn();
        loop {
            conn.sync().expect("a round trip");
            let Some(event) = conn.poll_for_event().expect("the connection holds") else {
                thread::sleep(Duration::from_millis(5));
                continue;
            };
            let Event::SelectionRequest(asked) = event else {
                continue;
            };
            assert_eq!(asked.target, asker.atoms.SAVE_TARGETS);
            let forms = self::asker()
                .forms(MOST)
                .expect("the app that ends answers");
            let took = Server::start(forms, false, PATIENCE).expect("the manager owns it");
            let told = SelectionNotifyEvent {
                response_type: SELECTION_NOTIFY_EVENT,
                sequence: 0,
                time: asked.time,
                requestor: asked.requestor,
                selection: asked.selection,
                target: asked.target,
                property: asked.property,
            };
            let sent = conn.send_event(false, asked.requestor, EventMask::NO_EVENT, told);
            sent.expect("asked").check().expect("the app is told");
            return took;
        }
    })
}

fn same(now: &[Form], then: &[Form]) -> bool {
    let form = |form: &Form| (form.target, form.kind, form.bytes.clone());
    now.len() == then.len() && now.iter().map(form).eq(then.iter().map(form))
}

/// Holds that a text put there is what an app pastes, and that what the person
/// had there, a picture among it, comes back whole and outlives offhand, and
/// that nothing of it is touched where it could not.
pub(crate) fn is_lent_and_given_back() {
    let mut ours = LinuxClipboard::new(PATIENCE);
    if asker().owned().expect("the server answers") {
        println!("NOT VERIFIED: the clipboard: this display has something on it");
        return;
    }
    let nothing = ours.held().expect("an empty one is read");
    assert_eq!((nothing.stamp, nothing.text), (0, false));

    let (app, theirs) = persons_app();
    let refused = ours.keep().expect_err("no manager keeps it after offhand");
    assert_eq!(refused.code, ErrorCode::Refused, "{refused:?}");
    assert_eq!(ours.text(MOST).expect("the app answers still"), "theirs");
    println!("RAN: with no clipboard manager what an app has there was left alone");

    let manager = manager();
    let before = ours.held().expect("it is read");
    assert!(before.text && !before.secret, "{before:?}");
    ours.keep().expect("it is kept");
    ours.put("a long text, \u{0639}\u{0631}\u{0628}\u{064a}")
        .expect("it is put there");
    let put = ours.held().expect("it is read");
    assert_ne!(put.stamp, before.stamp);
    let pasted = asker().text().expect("an app pastes it");
    assert_eq!(pasted, "a long text, \u{0639}\u{0631}\u{0628}\u{064a}");
    drop(app);

    ours.give_back(false).expect("it is given back");
    let forms = asker().forms(MOST).expect("an app pastes the person's own");
    assert!(same(&forms, &theirs), "every form of it, whole");
    drop(ours);
    let took = manager.join().expect("the manager took it over");
    let forms = asker().forms(MOST).expect("an app pastes it after offhand");
    assert!(same(&forms, &theirs), "every form of it, whole");
    drop(took);
    println!("RAN: a text was pasted, and a text and a picture came back and outlived offhand");

    // An empty one is given back empty, and one that is dropped as well.
    let mut ours = LinuxClipboard::new(PATIENCE);
    ours.keep().expect("nothing is there to lose");
    ours.put("x").expect("it is put there");
    drop(ours);
    let Held { stamp, .. } = asker().held().expect("it is read");
    assert_eq!(stamp, 0, "nobody owns it");
}
