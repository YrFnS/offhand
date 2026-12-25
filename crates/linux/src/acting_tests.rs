//! What `acting` asks of an X server. The answers are decided by small
//! functions that these tests run on stand-in replies; the ignored tests
//! ask a real X server (`platform_tests` says how to run them) and need
//! it alone. A server that is XWayland, has no XTEST or gives the
//! extensions no answer is not one a test can start, so the tests name
//! another extension of Xvfb as XWayland's, and hand the probe a stop key
//! that is no key. The other tests ask a stand-in X server (`Standin`),
//! a listener that does the handshake, names every atom and answers every
//! `QueryExtension` with the extensions it was told to announce, and
//! nothing else: with it nothing touches a display, and a server that has
//! no XTEST, announces XWayland or breaks the connection can be asked.
//! The window manager that lists nothing is run by `tests/linux_doctor.rs`
//! of the binary.

use std::io::{Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::thread::{JoinHandle, sleep, spawn};
use std::time::Duration;
use std::{env, fs, process};

use offhand_core::actions::{Key, NamedKey};
use offhand_core::error::{Error, ErrorCode};
use x11rb::errors::{ConnectionError, ReplyError};

use crate::acting::{answered, at_least_2_1, probe};
use crate::display_name::Named;
use crate::platform_tests::PATIENCE;
use crate::x11::Desktop;

fn escape() -> Result<Key, Error> {
    Ok(Key::Named(NamedKey::Escape))
}

#[test]
fn xinput_older_than_2_1_is_unsupported() {
    for (major, minor) in [(0, 0), (1, 5), (2, 0)] {
        let error = at_least_2_1(major, minor).expect_err("too old");
        assert_eq!(error.code, ErrorCode::Unsupported, "{major}.{minor}");
        assert!(error.message.contains(&format!("{major}.{minor}")));
    }
    for (major, minor) in [(2, 1), (2, 4), (3, 0)] {
        at_least_2_1(major, minor).expect("new enough");
    }
}

#[test]
fn a_reply_that_is_an_error_or_missing_is_no_answer() {
    let sent = |reply: Result<u8, ReplyError>| -> Result<Result<u8, ReplyError>, ConnectionError> {
        Ok(reply)
    };
    assert_eq!(answered(sent(Ok(7)), "none").expect("a reply"), 7);
    let broken = sent(Err(ReplyError::ConnectionError(
        ConnectionError::UnknownError,
    )));
    let error = answered(broken, "none").expect_err("the server did not answer");
    assert_eq!(error.code, ErrorCode::Io);
    let missing = Err(ConnectionError::UnsupportedExtension);
    let error = answered::<u8>(missing, "no XTEST").expect_err("no extension");
    assert_eq!(
        (error.code, error.message.as_str()),
        (ErrorCode::Unsupported, "no XTEST")
    );
    let lost = Err(ConnectionError::UnknownError);
    let error = answered::<u8>(lost, "no XTEST").expect_err("a broken connection");
    assert_eq!(error.code, ErrorCode::Io);
}

#[test]
#[ignore = "asks the X server of the display"]
fn a_server_that_is_not_xwayland_is_asked_everything() {
    let desktop = Desktop::open(PATIENCE).expect("an X server");
    let found = probe(&desktop, PATIENCE, escape(), "XWAYLAND");
    assert_eq!(found.xwayland, Ok(false));
    for (name, probe) in [
        ("xtest", &found.xtest),
        ("xinput", &found.xinput),
        ("stop key", &found.stop_key),
    ] {
        assert_eq!(probe, &Some(Ok(())), "{name}");
    }
}

#[test]
#[ignore = "asks the X server of the display"]
fn a_server_that_announces_xwayland_is_asked_for_no_watch_and_no_input() {
    let desktop = Desktop::open(PATIENCE).expect("an X server");
    // XTEST stands for the extension that only XWayland announces.
    let found = probe(&desktop, PATIENCE, escape(), "XTEST");
    assert_eq!(found.xwayland, Ok(true));
    assert!(found.xtest.is_none() && found.xinput.is_none() && found.stop_key.is_none());
}

#[test]
#[ignore = "asks the X server of the display"]
fn a_stop_key_that_cannot_be_watched_is_the_words_of_the_failure() {
    let desktop = Desktop::open(PATIENCE).expect("an X server");
    let no_key = Err(Error::new(
        ErrorCode::InvalidConfig,
        "safety.stop_key is no key",
    ));
    let found = probe(&desktop, PATIENCE, no_key, "XWAYLAND");
    assert_eq!(
        found.stop_key,
        Some(Err("safety.stop_key is no key".to_owned()))
    );
    // The other probes do not depend on it.
    assert_eq!(found.xtest, Some(Ok(())));
}

/// An X server that is only the handshake, `InternAtom` and
/// `QueryExtension`, on a socket of its own.
struct Standin {
    folder: PathBuf,
    server: Option<JoinHandle<()>>,
}

/// Rounds `n` up to a multiple of four.
const fn padded(n: usize) -> usize {
    n.div_ceil(4) * 4
}

/// The setup reply of a server with one screen and no depths.
pub(crate) fn setup() -> Vec<u8> {
    let mut data = Vec::new();
    for word in [0_u32, 0x0200_0000, 0x001f_ffff, 256] {
        data.extend(word.to_le_bytes());
    }
    data.extend(0_u16.to_le_bytes()); // vendor length
    data.extend(u16::MAX.to_le_bytes()); // maximum request length
    data.extend([1, 0, 0, 0, 32, 32, 8, 255, 0, 0, 0, 0]);
    let screen: [u32; 5] = [0x20, 0x21, 0, 0, 0];
    screen
        .iter()
        .for_each(|word| data.extend(word.to_le_bytes()));
    for small in [100_u16, 100, 30, 30, 1, 1] {
        data.extend(small.to_le_bytes());
    }
    data.extend(0x22_u32.to_le_bytes()); // the root visual
    data.extend([0, 0, 24, 0]);
    let mut reply = vec![1, 0, 11, 0, 0, 0];
    reply.extend(
        u16::try_from(data.len() / 4)
            .expect("a short setup")
            .to_le_bytes(),
    );
    reply.extend(data);
    reply
}

/// What one connection says, until it ends. `announces` are the extensions
/// that are there; `breaks` ends the connection at the first question about
/// an extension.
fn serve(mut stream: UnixStream, announces: &[&str], breaks: bool) -> Option<()> {
    let mut head = [0_u8; 12];
    stream.read_exact(&mut head).ok()?;
    let name = usize::from(u16::from_le_bytes([head[6], head[7]]));
    let data = usize::from(u16::from_le_bytes([head[8], head[9]]));
    stream
        .read_exact(&mut vec![0; padded(name) + padded(data)])
        .ok()?;
    stream.write_all(&setup()).ok()?;
    let mut sequence = 0_u16;
    let mut atoms = 100_u32;
    loop {
        let mut start = [0_u8; 4];
        stream.read_exact(&mut start).ok()?;
        sequence = sequence.wrapping_add(1);
        let words = usize::from(u16::from_le_bytes([start[2], start[3]]));
        let mut body = vec![0; words * 4 - 4];
        stream.read_exact(&mut body).ok()?;
        let length = usize::from(u16::from_le_bytes([body[0], body[1]]));
        let asked = String::from_utf8_lossy(&body[4..4 + length.min(body.len() - 4)]).into_owned();
        let mut reply = [0_u8; 32];
        reply[0] = 1;
        reply[2..4].copy_from_slice(&sequence.to_le_bytes());
        match start[0] {
            // InternAtom: a name that must exist is none.
            16 => {
                atoms += 1;
                let atom = if start[1] == 1 { 0 } else { atoms };
                reply[8..12].copy_from_slice(&atom.to_le_bytes());
            }
            // QueryExtension.
            98 => {
                if breaks {
                    return None;
                }
                reply[8] = u8::from(announces.contains(&asked.as_str()));
                reply[9] = 130;
            }
            _ => continue,
        }
        stream.write_all(&reply).ok()?;
    }
}

impl Standin {
    fn start(test: &str, announces: &'static [&'static str], breaks: bool) -> Self {
        let folder = env::temp_dir().join(format!("offhand-linux-{}-{test}", process::id()));
        fs::create_dir_all(&folder).expect("a folder in the temporary folder");
        let listener = UnixListener::bind(folder.join("X7")).expect("a socket of the test's own");
        let server = spawn(move || {
            // A connection for each `Desktop`; the test makes one.
            if let Ok((stream, _)) = listener.accept() {
                serve(stream, announces, breaks);
            }
        });
        Self {
            folder,
            server: Some(server),
        }
    }

    fn desktop(&self) -> Desktop {
        let named = Named {
            number: 7,
            screen: 0,
        };
        Desktop::connect_at(&self.folder.join("X7"), named, ":7", PATIENCE)
            .unwrap_or_else(|error| panic!("the stand-in takes a connection: {error:?}"))
    }
}

impl Drop for Standin {
    fn drop(&mut self) {
        // The test's connection is gone by now, which ends the thread.
        if let Some(server) = self.server.take() {
            _ = server.join();
        }
        _ = fs::remove_dir_all(&self.folder);
    }
}

fn no_key() -> Result<Key, Error> {
    Err(Error::new(ErrorCode::InvalidConfig, "no key"))
}

#[test]
fn a_server_with_no_extension_has_no_xtest_no_xinput_and_no_window_manager() {
    let standin = Standin::start("none", &[], false);
    let desktop = standin.desktop();
    let found = probe(&desktop, PATIENCE, no_key(), "XWAYLAND");
    drop(desktop);
    assert_eq!(found.xwayland, Ok(false));
    for (name, probe) in [("xtest", &found.xtest), ("xinput", &found.xinput)] {
        let Some(Err(words)) = probe else {
            panic!("{name} is a failure: {probe:?}");
        };
        assert!(words.contains(&name.replace("xtest", "XTEST").replace("xinput", "XInput")));
    }
    assert_eq!(found.stop_key, Some(Err("no key".to_owned())));
    let Err(words) = &found.windows else {
        panic!("no window manager: {:?}", found.windows);
    };
    assert!(words.contains("_NET_SUPPORTING_WM_CHECK"), "{words}");
}

#[test]
fn a_server_that_announces_xwayland_gets_no_check_of_drive_mode() {
    let standin = Standin::start("xwayland", &["XWAYLAND"], false);
    let desktop = standin.desktop();
    let found = probe(&desktop, PATIENCE, no_key(), "XWAYLAND");
    drop(desktop);
    assert_eq!(found.xwayland, Ok(true));
    assert!(found.xtest.is_none() && found.xinput.is_none() && found.stop_key.is_none());
}

#[test]
fn a_server_that_breaks_when_asked_for_xwayland_is_unknown_not_a_server_that_is_not() {
    let standin = Standin::start("breaks", &[], true);
    let desktop = standin.desktop();
    let found = probe(&desktop, PATIENCE, no_key(), "XWAYLAND");
    drop(desktop);
    let Err(words) = &found.xwayland else {
        panic!("the answer is unknown: {:?}", found.xwayland);
    };
    assert!(words.contains("stopped answering"), "{words}");
    // Nothing of drive mode is asked on that strength.
    assert!(found.xtest.is_none() && found.xinput.is_none() && found.stop_key.is_none());
}

/// An X server at `door` that takes one connection, does the setup and
/// names atoms at once, and answers every other question with a list of
/// four windows, `pause` after it came, or a byte of it after each such
/// pause when it `drips`. It ends with the connection.
pub(crate) fn slow(door: &Path, pause: Duration, drips: bool) {
    let listener = UnixListener::bind(door).expect("a socket in the folder");
    let serve = move || -> std::io::Result<()> {
        let (mut stream, _) = listener.accept()?;
        let mut head = [0_u8; 12];
        stream.read_exact(&mut head)?;
        // The key held for the display, by the name of its kind.
        let held = |at: usize| usize::from(u16::from_le_bytes([head[at], head[at + 1]]));
        stream.read_exact(&mut vec![0; padded(held(6)) + padded(held(8))])?;
        stream.write_all(&setup())?;
        for sequence in 1_u16.. {
            let mut start = [0_u8; 4];
            stream.read_exact(&mut start)?;
            let words = usize::from(u16::from_ne_bytes([start[2], start[3]]));
            stream.read_exact(&mut vec![0; words * 4 - 4])?;
            const INTERN_ATOM: u8 = 16;
            const NO_ANSWER: [u8; 3] = [36, 37, 54];
            if NO_ANSWER.contains(&start[0]) {
                continue;
            }
            let mut answer = vec![0; 48];
            (answer[0], answer[1]) = (1, 32);
            answer[2..4].copy_from_slice(&sequence.to_ne_bytes());
            for (at, word) in [(4, 4_u32), (8, 33), (16, 4), (32, 71), (36, 72), (40, 73)] {
                answer[at..at + 4].copy_from_slice(&word.to_ne_bytes());
            }
            if start[0] == INTERN_ATOM {
                answer[4..8].fill(0);
                stream.write_all(&answer[..32])?;
            } else if drips {
                for byte in answer {
                    sleep(pause);
                    stream.write_all(&[byte])?;
                }
            } else {
                sleep(pause);
                stream.write_all(&answer)?;
            }
        }
        Ok(())
    };
    spawn(serve);
}
