//! Rows of `PLAN.md` that read `compiles` for Linux although the code under
//! them is OS-independent, run through the built binary as `offhand act` on a
//! private X server with a window manager, the accessibility registry and the
//! GTK 3 stand-in app (`fixtures/standin.py rows`). Ignored by default; run
//! as `linux_mcp` says. This part: the default dry run, the safety gate in
//! both modes, the risk rules, the password field, `open`, and the look at
//! the screen after a batch.
//!
//! No line reads the person's answer: Linux cannot ask yet, so every line the
//! gate asks about ends `needs_confirm`. A test asserts that code and the
//! app's own state file (nothing happened), never the message's wording.

#![cfg(target_os = "linux")]

mod linux_mcp_support;

use std::fs;

use linux_mcp_support::{Rig, Run, act, config, observe, run};
use serde_json::Value;

const A: &str = "Stand-in A";
const NONE: [(&str, &str); 0] = [];

/// The stop of the batch: its error code and the line it reached.
fn stopped(run: &Run) -> (String, u64) {
    let data = &run.json()["data"];
    (run.code(), data["stopped"]["line"].as_u64().unwrap_or(0))
}

#[test]
#[ignore = "starts a window manager and a GTK app on the X display and runs offhand act"]
fn the_default_is_a_dry_run_that_prints_the_plan_and_posts_nothing() {
    let mut rig = Rig::new();
    let app = rig.standin_rows(A);
    let empty = config(rig.scratch(), "empty.toml", "");
    let read = observe(A, &empty, &NONE).expect("the window reads");
    let press = read.id("button", "Press");
    // A dry run reads no screen, so it judges a shortcut, not a button's label.
    let lines = [format!("click #{press}"), "key ctrl+q".to_owned()];
    let args = |mode: &'static [&'static str]| {
        let mut args = vec![
            "act",
            "--window",
            &read.handle,
            "--snapshot",
            &read.mark,
            "--json",
        ];
        args.extend_from_slice(mode);
        args.extend(lines.iter().map(String::as_str));
        run(&args, &empty, &NONE, None)
    };
    for mode in [&[][..], &["--mode", "dry-run"]] {
        let printed = args(mode);
        let data = printed.json()["data"].clone();
        assert_eq!(
            (printed.code, &data["mode"]),
            (0, &Value::from("dry-run")),
            "{}",
            printed.out
        );
        let decisions: Vec<&Value> = data["steps"]
            .as_array()
            .expect("steps")
            .iter()
            .map(|s| &s["decision"])
            .collect();
        assert_eq!(decisions[0], "allow", "{}", printed.out);
        assert_ne!(
            decisions[1], "allow",
            "a risk shortcut is not allowed: {}",
            printed.out
        );
        println!("RAN: offhand act {mode:?} on the stand-in: dry-run, decisions {decisions:?}");
    }
    app.stays("nothing pressed by a dry run", |s| {
        s["press"] == 0 && s["delete"] == 0
    });

    // `default_mode` of the settings file changes what a run with no --mode does.
    let background = config(
        rig.scratch(),
        "background.toml",
        "default_mode = \"background\"\n",
    );
    let ran = act(A, &background, &NONE, None, &[&lines[0]]);
    assert_eq!(ran.json()["data"]["mode"], "background", "{}", ran.out);
    app.wait_state("one press from the default mode background", |s| {
        s["press"] == 1
    });
    println!(
        "RAN: offhand act with default_mode = \"background\" and no --mode: ran in background, the app's press count 1"
    );
}

#[test]
#[ignore = "starts a window manager and a GTK app on the X display and runs offhand act"]
fn risk_words_and_shortcuts_end_needs_confirm_in_both_modes_and_nothing_is_sent() {
    let mut rig = Rig::new();
    let app = rig.standin_rows(A);
    // A question nobody answers ends after 400 ms, not the 30 s default.
    let empty = config(
        rig.scratch(),
        "empty.toml",
        "[safety]\nconfirm_millis = 400\n",
    );
    let word = config(
        rig.scratch(),
        "word.toml",
        "[safety]\nrisk_words = [\"lock\"]\nconfirm_millis = 400\n",
    );
    let read = observe(A, &empty, &NONE).expect("the window reads");
    let (delete, lock) = (read.id("button", "Delete"), read.id("button", "Lock"));
    for mode in ["drive", "background"] {
        let ran = act(A, &empty, &NONE, Some(mode), &[&format!("click #{delete}")]);
        assert_eq!(
            stopped(&ran),
            ("needs_confirm".to_owned(), 1),
            "{mode}: {}",
            ran.out
        );
        // A word the person's settings file adds is judged the same way.
        let ran = act(A, &word, &NONE, Some(mode), &[&format!("click #{lock}")]);
        assert_eq!(
            stopped(&ran),
            ("needs_confirm".to_owned(), 1),
            "{mode}: {}",
            ran.out
        );
        app.stays("Delete and Lock not pressed", |s| {
            s["delete"] == 0 && s["lock"] == 0
        });
        println!(
            "RAN: offhand act --mode {mode}: click on Delete (default word) and on Lock (risk_words = [\"lock\"]): needs_confirm, the app's counts 0"
        );
    }
    // Without that word the same line runs, so the word and not the mode held it back.
    let ran = act(
        A,
        &empty,
        &NONE,
        Some("drive"),
        &[&format!("click #{lock}")],
    );
    assert_eq!(ran.code, 0, "{}", ran.out);
    app.wait_state("Lock pressed once", |s| s["lock"] == 1);

    // A risky shortcut: no key reaches the window; a harmless chord does.
    let ran = act(A, &empty, &NONE, Some("drive"), &["key ctrl+q"]);
    assert_eq!(
        stopped(&ran),
        ("needs_confirm".to_owned(), 1),
        "{}",
        ran.out
    );
    app.stays("ctrl+q never reached the window", |s| {
        s["keys"] == serde_json::json!([])
    });
    let ran = act(A, &empty, &NONE, Some("drive"), &["key ctrl+a"]);
    assert_eq!(ran.code, 0, "{}", ran.out);
    app.wait_state("the harmless chord arrived", |s| {
        s["keys"].to_string().contains("ctrl+a")
    });
    println!(
        "RAN: offhand act --mode drive: key ctrl+q needs_confirm and the window's keys stayed []; key ctrl+a arrived as {:?}",
        app.state()["keys"]
    );
}

#[test]
#[ignore = "starts a window manager and a GTK app on the X display and runs offhand act"]
fn typing_into_a_password_field_and_opening_outside_the_schemes_need_confirmation() {
    let mut rig = Rig::new();
    let app = rig.standin_rows(A);
    // A question nobody answers ends after 400 ms, not the 30 s default.
    let empty = config(
        rig.scratch(),
        "empty.toml",
        "[safety]\nconfirm_millis = 400\n",
    );
    let read = observe(A, &empty, &NONE).expect("the window reads");
    let (secret, notes) = (read.id("field", "Secret"), read.id("field", "Notes"));
    let click = format!("click #{secret}");
    for (turn, line) in ["type \"x\"", "key a", "key shift+b"]
        .into_iter()
        .enumerate()
    {
        let ran = act(A, &empty, &NONE, Some("drive"), &[&click, line]);
        assert_eq!(
            stopped(&ran),
            ("needs_confirm".to_owned(), 2),
            "{line}: {}",
            ran.out
        );
        // The field holds nothing by the app's own word, and no key arrived.
        app.stays("the password field is empty", |s| {
            s["secret"] == 0 && s["keys"] == serde_json::json!([])
        });
        println!(
            "RAN: offhand act --mode drive \"click #{secret}\" then {line}: needs_confirm at line 2, the field's length {} (turn {turn})",
            app.state()["secret"]
        );
    }
    // The same line into the plain field is typed, so the field and not the line was judged.
    let ran = act(
        A,
        &empty,
        &NONE,
        Some("drive"),
        &[&format!("click #{notes}"), "type \"hi\""],
    );
    assert_eq!(ran.code, 0, "{}", ran.out);
    app.wait_state("the plain field holds hi", |s| s["text"] == "hi");

    // `open`: a folder and a `file:` address start nothing; an allowed address does.
    let places = rig.scratch().join("places");
    let (data, conf) = (places.join("data"), places.join("conf"));
    fs::create_dir_all(data.join("applications")).expect("folders");
    fs::create_dir_all(&conf).expect("folders");
    let marker = places.join("opened");
    let handler = places.join("handler.sh");
    fs::write(
        &handler,
        format!("#!/bin/sh\necho \"$@\" >> '{}'\n", marker.display()),
    )
    .expect("script");
    run(&["version"], &empty, &NONE, None);
    let chmod = std::process::Command::new("chmod")
        .arg("+x")
        .arg(&handler)
        .status();
    assert!(chmod.expect("chmod runs").success());
    let entry = format!(
        "[Desktop Entry]\nType=Application\nName=Hand\nExec={} %U\nMimeType=inode/directory;x-scheme-handler/https;\n",
        handler.display()
    );
    fs::write(data.join("applications/h.desktop"), entry).expect("entry");
    let mime =
        "[Default Applications]\ninode/directory=h.desktop\nx-scheme-handler/https=h.desktop\n";
    fs::write(conf.join("mimeapps.list"), mime).expect("mimeapps");
    let env = [
        ("XDG_DATA_HOME", data.to_str().expect("path")),
        ("XDG_CONFIG_HOME", conf.to_str().expect("path")),
    ];
    let folder = places.display().to_string();
    let outside = [
        (format!("open \"{folder}\""), "needs_confirm"),
        ("open \"file:///etc/hostname\"".to_owned(), "unsupported"),
    ];
    for (line, code) in outside {
        let ran = act(A, &empty, &env, Some("drive"), &[&line]);
        assert_eq!(stopped(&ran), (code.to_owned(), 1), "{line}: {}", ran.out);
        println!("RAN: offhand act --mode drive {line}: {code}");
    }
    assert!(
        !marker.exists(),
        "no handler was started by a folder or a file: address"
    );
    let ran = act(
        A,
        &empty,
        &env,
        Some("drive"),
        &["open \"https://example.com\""],
    );
    assert_eq!(ran.code, 0, "{}", ran.out);
    let opened = fs::read_to_string(&marker);
    let opened = linux_mcp_support::wait_for(|| fs::read_to_string(&marker).ok()).or(opened.ok());
    assert_eq!(
        opened.map(|text| text.trim().to_owned()),
        Some("https://example.com".to_owned())
    );
    println!(
        "RAN: offhand act --mode drive open \"https://example.com\": the stand-in handler wrote its marker; the folder and file: lines left it unwritten"
    );
}

#[test]
#[ignore = "starts a window manager and a GTK app on the X display and runs offhand act"]
fn after_a_batch_the_screen_is_looked_at_a_bounded_number_of_times() {
    let mut rig = Rig::new();
    let app = rig.standin_rows(A);
    let dir = rig.scratch();
    let empty = config(dir, "empty.toml", "");
    let two = config(
        dir,
        "two.toml",
        "[limits]\nchange_looks = 2\nchange_pause_millis = 50\n",
    );
    let off = config(dir, "off.toml", "[limits]\nchange_looks = 0\n");
    let read = observe(A, &empty, &NONE).expect("the window reads");
    let (agree, lock) = (read.id("checkbox", "Agree"), read.id("button", "Lock"));
    let screen = |config, line: &str| {
        let ran = act(A, config, &NONE, Some("drive"), &[line]);
        assert_eq!(ran.code, 0, "{}", ran.out);
        let screen = ran.json()["data"]["screen"].clone();
        (
            screen["state"].as_str().unwrap_or_default().to_owned(),
            screen["looks"].as_u64(),
        )
    };
    let seen = screen(&empty, &format!("click #{agree}"));
    app.wait_state("the box ticked", |s| s["checked"] == true);
    assert_eq!(seen, ("changed".to_owned(), Some(1)));
    // The first click moves the keyboard to Lock, which is a change too.
    assert_eq!(screen(&empty, &format!("click #{lock}")).0, "changed");
    assert_eq!(
        screen(&empty, &format!("click #{lock}")),
        ("unchanged".to_owned(), Some(3))
    );
    assert_eq!(
        screen(&two, &format!("click #{lock}")),
        ("unchanged".to_owned(), Some(2))
    );
    assert_eq!(
        screen(&off, &format!("click #{lock}")),
        ("not_looked".to_owned(), Some(0))
    );
    app.wait_state("four Lock presses", |s| s["lock"] == 4);
    println!(
        "RAN: offhand act --mode drive: a click on the box was seen changed at look 1 (the app's checked true); a click on Lock was unchanged after 3 looks, after 2 with limits.change_looks = 2, not_looked with 0"
    );
}
