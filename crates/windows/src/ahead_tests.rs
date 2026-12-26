//! A yes given ahead reaches this program's processes, and only from them.

use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use offhand_core::platform::{Ahead, Holds, MadeBy, WindowHandle};

use crate::ahead::{door, held, hold, name};

fn yes(window: u64) -> Ahead {
    Ahead {
        // No window has so high a number, and each run has its own.
        window: WindowHandle(u64::from(std::process::id()) << 32 | window),
        by: MadeBy::Process { id: 4, started: 9 },
        site: Some("https://chat.example".to_owned()),
    }
}

fn for_a_minute() -> Holds {
    let holds = Holds::default();
    holds.renew(Duration::from_secs(60));
    holds
}

#[test]
fn a_yes_that_is_held_is_told_each_time_and_to_all_at_once() {
    let yes = yes(1);
    assert_eq!(held(yes.window), None);
    let holds = for_a_minute();
    hold(&yes, holds.clone()).unwrap();
    for _ in 0..20 {
        assert_eq!(held(yes.window).as_ref(), Some(&yes));
    }
    thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| assert_eq!(held(yes.window).as_ref(), Some(&yes)));
        }
    });
    assert_eq!(held(self::yes(2).window), None);
    assert!(hold(&yes, for_a_minute()).is_err(), "one holds it already");
    // Its pipe is still there, as when the process that ends it hangs.
    holds.end();
    assert_eq!(held(yes.window), None);
}

const HOLDS: &str = "OFFHAND_TEST_HOLDS";

/// Not a test: what a copy of this program runs, until it is ended.
#[test]
#[ignore = "the stand-in another test starts"]
fn stand_in_that_holds_a_yes() {
    let Ok(window) = std::env::var(HOLDS) else {
        return;
    };
    let window = window.parse().unwrap();
    let yes = Ahead {
        window: WindowHandle(window),
        ..yes(0)
    };
    hold(&yes, for_a_minute()).unwrap();
    thread::sleep(Duration::from_secs(60));
}

#[test]
fn another_process_of_this_program_is_believed_until_it_ends() {
    let yes = yes(4);
    let mut other = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "--ignored"])
        .arg("ahead_tests::stand_in_that_holds_a_yes")
        .env(HOLDS, yes.window.0.to_string())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let until = Instant::now() + Duration::from_secs(30);
    let mut said = None;
    while said.is_none() && Instant::now() < until {
        said = held(yes.window);
        thread::sleep(Duration::from_millis(20));
    }
    _ = other.kill();
    _ = other.wait();
    assert_eq!(said.as_ref(), Some(&yes));
    assert_eq!(held(yes.window), None, "it went with its process");
}

/// Any program can make a pipe of that name and say what it likes.
#[test]
fn a_yes_from_another_program_is_none() {
    let yes = yes(3);
    let script = format!(
        "$p = New-Object IO.Pipes.NamedPipeServerStream('offhand-allow-{}', 'Out', 9); \
         [Console]::Out.WriteLine('up'); $p.WaitForConnection(); \
         $b = [Text.Encoding]::UTF8.GetBytes(\"4 9 page https://chat.example`n\"); \
         $p.Write($b, 0, $b.Length); $p.Dispose()",
        yes.window.0
    );
    const NO_WINDOW: u32 = 0x0800_0000;
    let mut other = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .stdout(Stdio::null())
        .creation_flags(NO_WINDOW)
        .spawn()
        .unwrap();
    let pipe = format!("offhand-allow-{}", yes.window.0);
    let until = Instant::now() + Duration::from_secs(60);
    // Its name is looked for in the list, which opens nothing.
    let there = || {
        let pipes = std::fs::read_dir(r"\\.\pipe\").unwrap();
        pipes.flatten().any(|one| one.file_name() == *pipe)
    };
    while !there() {
        assert!(Instant::now() < until, "the other program made no pipe");
        thread::sleep(Duration::from_millis(20));
    }
    let said = held(yes.window);
    _ = other.kill();
    _ = other.wait();
    assert_eq!(said, None);
}

/// One that a debugger holds, or a computer that is too busy, answers nothing.
#[test]
fn a_holder_that_never_answers_holds_nobody_up() {
    let yes = yes(5);
    let _silent = door(&name(yes.window), true).unwrap();
    let began = Instant::now();
    assert_eq!(held(yes.window), None);
    assert!(began.elapsed() < Duration::from_secs(5));
}
