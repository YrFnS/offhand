//! The `--json` envelope and its error codes, and the settings file found in
//! the XDG config folder, through the built binary on a private X server with
//! the stand-in app, as `linux_rows` says.

#![cfg(target_os = "linux")]

mod linux_mcp_support;

use std::fs;

use linux_mcp_support::{Rig, act, config, exec, observe, run, tests_dir};

const A: &str = "Stand-in A";
const NONE: [(&str, &str); 0] = [];

#[test]
#[ignore = "starts a window manager and a GTK app on the X display and runs offhand act"]
fn every_json_answer_is_one_envelope_and_the_codes_the_linux_build_makes_are_stable() {
    let mut rig = Rig::new();
    let app = rig.standin_rows(A);
    // A question nobody answers ends after 400 ms, not the 30 s default.
    let empty = config(
        rig.scratch(),
        "empty.toml",
        "[safety]\nconfirm_millis = 400\n",
    );
    let one = config(rig.scratch(), "one.toml", "[limits]\nsession_lines = 1\n");
    let read = observe(A, &empty, &NONE).expect("the window reads");
    let delete = read.id("button", "Delete");
    let stale = run(
        &[
            "act",
            "--mode",
            "drive",
            "--window",
            &read.handle,
            "--snapshot",
            "0000000000000000",
            "--json",
            "wait 1",
        ],
        &empty,
        &NONE,
        None,
    );
    let runs = [
        ("stale_ref", stale),
        (
            "needs_drive",
            act(A, &empty, &NONE, Some("background"), &["key a"]),
        ),
        (
            "needs_confirm",
            act(
                A,
                &empty,
                &NONE,
                Some("drive"),
                &[&format!("click #{delete}")],
            ),
        ),
        (
            "refused",
            act(A, &one, &NONE, Some("drive"), &["wait 1", "wait 1"]),
        ),
        (
            "unsupported",
            exec(
                &["windows", "--json"],
                Some(&empty),
                &[("DISPLAY", "")],
                None,
            ),
        ),
    ];
    for (code, ran) in &runs {
        let envelope = ran.json();
        let keys: Vec<&String> = envelope.as_object().expect("one object").keys().collect();
        assert!(
            keys.iter()
                .all(|k| ["command", "data", "error", "ok", "version"].contains(&k.as_str())),
            "{keys:?}"
        );
        assert_eq!(envelope["version"], 1);
        assert_eq!(ran.code(), *code, "{}", ran.out);
        println!(
            "RAN: offhand --json: {code} (exit {}, ok {})",
            ran.code, envelope["ok"]
        );
    }
    // Every command the row names prints one envelope of the same shape.
    let picture = rig.scratch().join("shot.png");
    let (picture, script) = (
        picture.to_str().expect("path"),
        tests_dir().join("fixtures/run_done.txt"),
    );
    let script = script.to_str().expect("path");
    let commands: [&[&str]; 8] = [
        &["apps", "--json"],
        &["displays", "--json"],
        &["windows", "--json"],
        &["observe", "--title", A, "--json"],
        &["bench", "--title", A, "--runs", "1", "--json"],
        &["doctor", "--json"],
        &["screenshot", "--title", A, "--out", picture, "--json"],
        &[
            "run",
            "--script",
            script,
            "--window",
            &read.handle,
            "--json",
            "tidy",
        ],
    ];
    for args in commands {
        let ran = run(args, &empty, &NONE, None);
        let envelope = ran.json();
        assert_eq!(envelope["command"], args[0], "{}", ran.out);
        assert!(
            envelope["ok"].is_boolean() && envelope["version"] == 1,
            "{}",
            ran.out
        );
        println!(
            "RAN: offhand {} --json: one envelope, ok {}, exit {}",
            args[0], envelope["ok"], ran.code
        );
    }
    app.stays("none of the lines acted", |s| {
        s["delete"] == 0 && s["press"] == 0
    });
}

#[test]
#[ignore = "starts a window manager and a GTK app on the X display and runs offhand act"]
fn the_settings_file_in_the_xdg_config_folder_is_found_changes_a_run_and_a_bad_one_is_refused() {
    let mut rig = Rig::new();
    let app = rig.standin_rows(A);
    let home = rig.scratch().join("xdg-config");
    fs::create_dir_all(home.join("offhand")).expect("folder");
    let file = home.join("offhand/config.toml");
    let env = [("XDG_CONFIG_HOME", home.to_str().expect("a number"))];
    let empty = config(rig.scratch(), "empty.toml", "");
    let read = observe(A, &empty, &NONE).expect("the window reads");
    let act_found = |lines: &[&str]| {
        let mut args = vec![
            "act",
            "--window",
            &read.handle,
            "--snapshot",
            &read.mark,
            "--json",
        ];
        args.extend_from_slice(lines);
        exec(&args, None, &env, None)
    };
    // No file: the defaults, and a dry run.
    let ran = act_found(&["wait 1", "wait 1"]);
    assert_eq!(ran.json()["data"]["mode"], "dry-run", "{}", ran.out);
    // A file there: its settings change what the same command does.
    fs::write(
        &file,
        "default_mode = \"background\"\n[limits]\nbatch_lines = 1\n",
    )
    .expect("file");
    let ran = act_found(&["wait 1", "wait 1"]);
    assert_eq!(ran.code(), "invalid_command", "{}", ran.out);
    let ran = act_found(&["wait 1"]);
    assert_eq!(ran.json()["data"]["mode"], "background", "{}", ran.out);
    println!(
        "RAN: offhand act with XDG_CONFIG_HOME/offhand/config.toml (default_mode background, limits.batch_lines 1): background, and two lines refused"
    );
    // A bad one is refused, with the message that names the file and the setting.
    for (text, named) in [
        ("[safety]\nrisk_keys = [\"ctrl+nope\"]\n", "risk key"),
        ("defualt_mode = \"drive\"\n", "defualt_mode"),
    ] {
        fs::write(&file, text).expect("file");
        let ran = exec(&["windows"], None, &env, None);
        let said = format!("{}{}", ran.out, ran.err);
        assert!(
            ran.code != 0 && said.contains("config.toml") && said.contains(named),
            "{said}"
        );
        println!(
            "RAN: offhand windows with a bad settings file: exit {}, {}",
            ran.code,
            said.trim()
        );
    }
    app.stays("nothing pressed", |s| s["press"] == 0);
}
