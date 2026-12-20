//! Which window shows at a screen point and which element is there, on a
//! private X server with the stand-in app, as `linux_rows` says: asked of
//! the platform directly (the only way to reach a point on the title bar, on
//! the frame or off the screen, which a pixel of a picture is never) and
//! through `offhand mcp`, whose click on a pixel core judges by the element
//! the platform names there. The stand-in's own state file is the witness
//! of what was pressed; a bare X window of `fixtures/cover.py` is what lies
//! over the button.

#![cfg(target_os = "linux")]
#![cfg(target_os = "linux")]

mod linux_mcp_support;
mod linux_point_support;

use std::fs;
use std::process::Command;

use linux_mcp_support::{Rig, wait_for};
use linux_point_support::*;
use offhand_core::actions::WindowChange;
use offhand_core::perception::Role;
use offhand_core::platform::Platform;
use serde_json::json;

#[test]
#[ignore = "starts a window manager and a GTK app on the X display and speaks MCP to offhand"]
fn a_point_is_judged_by_the_element_and_the_window_the_server_has_there_under_openbox() {
    let rig = Rig::new();
    let app = app(&rig);
    let Seen {
        mut platform,
        window,
        tree,
    } = see();
    let handle = window.handle;
    let b = window.bounds;

    // A point on a harmless button, on Delete, on the password field.
    for (name, role) in [("Press", Role::Button), ("Delete", Role::Button)] {
        let (x, y) = middle(find(&tree, name));
        assert_eq!(platform.shows_at(handle, x, y), Ok(true), "{name}");
        let there = platform.element_at(handle, x, y).expect("an answer");
        let there = there.unwrap_or_else(|| panic!("an element at {name}"));
        assert_eq!((there.name.as_str(), there.role), (name, role));
        let mine = find(&tree, name);
        assert_eq!(
            (there.bounds, there.state),
            (mine.bounds, mine.state),
            "{name}"
        );
        assert!(there.children.is_empty());
    }
    let (x, y) = middle(find(&tree, "Secret"));
    let secret = platform.element_at(handle, x, y).expect("an answer");
    let secret = secret.expect("the password field");
    assert!(
        secret.state.password && secret.value.is_none(),
        "{secret:?}"
    );
    assert!(!format!("{secret:?}").contains(SECRET));
    assert_eq!(app.state()["secret"], SECRET.len());

    // The title bar and the frame belong to the window, and have no element.
    let [left, right, top, _] = frame(handle);
    let (title, side) = ((b.x + 40, b.y - top / 2), (b.x - left / 2 - 1, b.y + 40));
    for (x, y) in [title, side] {
        if y < b.y || x < b.x {
            assert_eq!(platform.shows_at(handle, x, y), Ok(true), "frame {x},{y}");
            assert_eq!(platform.element_at(handle, x, y), Ok(None), "frame {x},{y}");
        }
    }
    // Just outside the frame: nothing of this window.
    let outside = [
        (b.x - left - 1, b.y + 40),
        (b.x + b.width as i32 + right + 1, b.y + 40),
        (b.x + 40, b.y - top - 1),
    ];
    for (x, y) in outside {
        assert_eq!(platform.shows_at(handle, x, y), Ok(false), "{x},{y}");
        assert_eq!(platform.element_at(handle, x, y), Ok(None), "{x},{y}");
    }

    // Through the binary: Press is pressed with no question, Delete asks,
    // and a click on the password field only gives it the keyboard; its
    // text is in no output.
    let mut server = rig.server("drive", "confirm_quick.toml");
    let (failed, said) = click(&mut server, "Press");
    assert!(!failed, "{said}");
    app.wait("a press by point", |s| s["press"] == 1);
    let (failed, said) = click(&mut server, "Delete");
    assert!(failed && said.contains("needs_confirm"), "{said}");
    let (failed, said) = click(&mut server, "Secret");
    assert!(!failed && !said.contains(SECRET), "{said}");
    app.stays("Delete and the password field untouched", |s| {
        s["delete"] == 0 && s["secret"] == SECRET.len() && s["press"] == 1
    });
    let seen = server.observe(json!({"title": TITLE}));
    assert!(!seen.reply.text.contains(SECRET));
    println!(
        "RAN: LinuxPlatform on openbox: shows_at and element_at at the middle of Press, Delete and \
         Secret (the password field, no value, its text in no output); the title bar and the \
         frame {title:?} {side:?} show the window with no element; points just outside the \
         frame show nothing; offhand mcp: a click on Press pressed it, on Delete \
         needs_confirm, on Secret only focused it, and the app's state is as it was"
    );

    // Part of the window off the screen: no point there shows it.
    let moved = platform.window(handle, Some(WindowChange::Move { x: -100, y: 60 }));
    let moved = moved.expect("the window moves");
    let tree = platform.snapshot(handle).expect("a snapshot");
    let (x, y) = middle(find(&tree, "Delete"));
    assert!(x >= 0 && moved.bounds.x < 0, "{x} {:?}", moved.bounds);
    assert_eq!(platform.shows_at(handle, x, y), Ok(true));
    let seen = platform.element_at(handle, x, y).expect("an answer");
    assert_eq!(seen.map(|one| one.name), Some("Delete".to_owned()));
    for off in [(-50, y), (-1, y)] {
        assert_eq!(
            platform.shows_at(handle, off.0, off.1),
            Ok(false),
            "{off:?}"
        );
        assert_eq!(
            platform.element_at(handle, off.0, off.1),
            Ok(None),
            "{off:?}"
        );
    }
    println!(
        "RAN: the window moved to x {}: a point on it that is on the screen shows it and names \
         Delete, a point of it left of the screen shows nothing",
        moved.bounds.x
    );
}

#[test]
#[ignore = "starts a window manager and a GTK app on the X display, then stops the window manager"]
fn a_point_is_judged_the_same_with_no_window_manager() {
    let rig = Rig::new();
    let app = app(&rig);
    let Seen {
        mut platform,
        window,
        ..
    } = see();
    let handle = window.handle;
    // The window manager this test's rig started ends, as the process
    // this test captured: its list of windows stays, and the windows it
    // framed go back to the root window.
    let _list = StaleList;
    let managers = children_named("openbox");
    assert_eq!(
        managers.len(),
        1,
        "one window manager of this test: {managers:?}"
    );
    let pid = managers[0].to_string();
    assert!(
        Command::new("kill")
            .arg(&pid)
            .status()
            .expect("kill runs")
            .success()
    );
    // Its process has ended once it is a zombie or gone: its frames are undone.
    let ended = wait_for(|| {
        let stat = fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
        stat.rsplit(") ")
            .next()
            .is_none_or(|rest| rest.starts_with('Z'))
            .then_some(())
    });
    ended.expect("the window manager ends");
    // The handle is the one listed before; the stale list stays.
    let bare = platform.snapshot(handle).expect("the window is still read");
    let (x, y) = middle(find(&bare, "Delete"));
    assert_eq!(platform.shows_at(handle, x, y), Ok(true));
    let there = platform.element_at(handle, x, y).expect("an answer");
    assert_eq!(there.map(|one| one.name), Some("Delete".to_owned()));
    // Just outside the window's own rectangle: nothing.
    let b = bare.bounds.expect("the window's place");
    let past = (b.x + b.width as i32, b.y + 10);
    // Where a frame was, nothing now: the window is bare.
    let left = (b.x - 1, b.y + 10);
    for (x, y) in [past, left, (b.x + 10, b.y - 1)] {
        assert_eq!(platform.shows_at(handle, x, y), Ok(false), "{x},{y}");
        assert_eq!(platform.element_at(handle, x, y), Ok(None), "{x},{y}");
    }
    let _ = &app;
    drop(rig);
    println!(
        "RAN: with the window manager ended (no frame around the window), shows_at and element_at \
         at the middle of Delete say the window and Delete; the pixels just outside its \
         rectangle show nothing"
    );
}
