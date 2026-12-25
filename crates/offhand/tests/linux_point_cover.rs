//! A window laid over a button, of every kind a program can make, and the
//! click on the button under it, on a private X server with the stand-in
//! app, as `linux_point` says: the click is refused and nothing is pressed.

#![cfg(target_os = "linux")]

mod linux_mcp_support;
mod linux_point_support;

use linux_mcp_support::{Rig, listed, wait_for};
use linux_point_support::*;
use offhand_core::platform::Platform;
use serde_json::{Value, json};

#[test]
#[ignore = "starts a window manager and a GTK app on the X display and speaks MCP to offhand"]
fn a_window_over_the_button_makes_the_click_refused_whoever_made_it() {
    let rig = Rig::new();
    let app = app(&rig);
    let Seen {
        mut platform,
        window,
        tree,
    } = see();
    let handle = window.handle;
    let mut server = rig.server("drive", "confirm_quick.toml");
    let press = find(&tree, "Press").bounds.expect("a place");
    let (px, py) = middle(find(&tree, "Press"));
    let (dx, dy) = middle(find(&tree, "Notes"));
    let server_pid = children_named_binary();
    let stand_in = app.state()["pid"]
        .as_u64()
        .expect("the app's pid")
        .to_string();
    let server_pid = format!("pid={server_pid}");
    let same_app = format!("pid={stand_in}");
    let kinds: [(&str, Vec<&str>); 6] = [
        ("another app's window", vec!["title=Over"]),
        ("a window of the same app", vec!["title=Over", &same_app]),
        ("an override-redirect window", vec!["override"]),
        ("a window with no process id", vec!["title=Over", "nopid"]),
        ("an input-only window", vec!["override", "inputonly"]),
        (
            "a window with the mark of offhand's question, of offhand's own program",
            vec!["title=Over", "mark", &server_pid],
        ),
    ];
    for (what, flags) in &kinds {
        // The picture of a covered window is refused, so it is taken first.
        let seen = server.observe(json!({"title": TITLE, "screenshot": true}));
        let data: Value = serde_json::from_str(&seen.reply.text).expect("JSON");
        let (x, y) = pixel_of(&seen.elements, "Press", origin(&data));
        let cover = Cover::lay(press, flags);
        let hidden = wait_for(|| (platform.shows_at(handle, px, py) == Ok(false)).then_some(()));
        assert!(
            hidden.is_some(),
            "{what}: the window still shows at the button"
        );
        assert_eq!(platform.element_at(handle, px, py), Ok(None), "{what}");
        // Where the cover is not (the field above), the window shows.
        assert_eq!(platform.shows_at(handle, dx, dy), Ok(true), "{what}");
        if flags.contains(&"mark") {
            // The mark keeps offhand's own list from showing the window; the server's stack does.
            assert!(listed("Over").is_none(), "{what} is listed");
        }
        let reply = server.act(seen.number, &format!("click {x},{y}"));
        assert!(
            reply.failed && reply.text.contains("refused"),
            "{what}: {}",
            reply.text
        );
        // By its number it is held to the same.
        let line = format!("click #{}", seen.id("button", "Press"));
        let reply = server.act(seen.number, &line);
        assert!(
            reply.failed && reply.text.contains("refused"),
            "{what}: {}",
            reply.text
        );
        app.stays(&format!("{what}: nothing pressed"), |s| {
            s["press"] == 0 && s["delete"] == 0
        });
        drop(cover);
        wait_for(|| (platform.shows_at(handle, px, py) == Ok(true)).then_some(()))
            .expect("the window shows again");
        println!(
            "RAN: {what} laid over Press: shows_at false, element_at None, the click refused, press count 0"
        );
    }
    let (failed, said) = click(&mut server, "Press");
    assert!(!failed, "{said}");
    app.wait("the press with nothing over it", |s| s["press"] == 1);
    println!("RAN: with nothing over it the click on Press pressed it");
}
