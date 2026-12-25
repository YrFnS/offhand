//! Which text is a program's file name, and which Start menu entry it
//! picks. The entries here are made up: a name, and the file name of the
//! program it starts, or none for a Store app and an entry with no program
//! file. Nothing is read from the machine and nothing is opened.

use offhand_core::error::ErrorCode;

use crate::program::{choose, stem};

/// A Start menu as a person with an English Windows has it.
const MENU: [(&str, Option<&str>); 8] = [
    ("Character Map", Some("charmap.exe")),
    ("Calculator", None),
    ("Notepad", None),
    ("Command Prompt", Some("cmd.exe")),
    ("Developer Command Prompt", Some("cmd.exe")),
    ("Node.js", Some("node.exe")),
    ("Services", None),
    ("Paint Shop", Some("psp.exe")),
];

fn names<'a>(menu: &[(&'a str, Option<&str>)]) -> Vec<&'a str> {
    menu.iter().map(|(name, _)| *name).collect()
}

/// What `name` picks in `menu`, an error listing `listed` names at most.
fn pick_in(
    menu: &[(&str, Option<&str>)],
    name: &str,
    listed: usize,
) -> Result<usize, (ErrorCode, String)> {
    let program = |place: usize| menu[place].1.map(str::to_owned);
    choose(&names(menu), name, listed, program, |_| None)
        .map_err(|error| (error.code, error.message))
}

fn picked(name: &str) -> Result<usize, (ErrorCode, String)> {
    pick_in(&MENU, name, 10)
}

/// The answer for text that opens nothing, when no entry's name holds it.
fn neither(text: &str) -> (ErrorCode, String) {
    let message = format!(
        "no app is called `{text}`, so nothing was opened; `open` takes an app's whole name as \
         the Start menu lists it, or the file name of a listed app's program (`charmap` for \
         Character Map); this text is neither, and no program the Start menu does not list is \
         started. That text is in no app's name"
    );
    (ErrorCode::InvalidCommand, message)
}

#[test]
fn a_file_name_is_letters_digits_dashes_and_at_most_exe_in_any_case() {
    for (name, stemmed) in [
        ("winver", "winver"),
        ("WinVer", "winver"),
        ("winver.exe", "winver"),
        ("WINVER.EXE", "winver"),
        ("msinfo32", "msinfo32"),
        ("a-b_9", "a-b_9"),
        // A device's name with more after it is a file's name.
        ("console", "console"),
        ("com10", "com10"),
    ] {
        assert_eq!(stem(name).as_deref(), Some(stemmed), "{name}");
    }
}

#[test]
fn every_other_form_is_no_file_name_and_no_entrys_program_is_asked_for() {
    for name in [
        // A path, whole or not, and a drive.
        r"C:\Windows\System32\charmap.exe",
        r"System32\charmap",
        "System32/charmap",
        r".\charmap",
        r"..\charmap.exe",
        r"\\server\share\charmap.exe",
        "C:charmap",
        // Something after the name.
        "charmap /?",
        "charmap -a",
        "charmap a",
        "charmap\tcharmap",
        // Another kind of file.
        "charmap.cmd",
        "charmap.bat",
        "charmap.com",
        "charmap.ps1",
        "charmap.vbs",
        "charmap.js",
        "charmap.msc",
        "charmap.lnk",
        "charmap.scr",
        "charmap.dll",
        "notes.txt",
        "charmap.exe.lnk",
        "charmap.exe.exe",
        "char.map",
        // A dot or a space at the end, which Windows drops from a path.
        "charmap.",
        "charmap.exe.",
        "charmap.exe ",
        // A stream of a file.
        "charmap:stream",
        "charmap.exe:stream",
        "charmap.exe::$DATA",
        // A device.
        "con",
        "CON",
        "nul",
        "NUL.exe",
        "aux",
        "prn.exe",
        "com1",
        "COM0.exe",
        "lpt9",
        "conin$",
        // Nothing, and text a shell or the system would read as more.
        "",
        ".exe",
        "\"charmap\"",
        "%windir%",
        "$charmap",
        "~charmap",
        "char*",
        "char?ap",
        "charmap;cmd",
        "charmap&cmd",
        "charmap|cmd",
        "charmap,cmd",
        "charmap\0.exe",
        "charm\u{e0}p",
        "\u{ff43}harmap",
    ] {
        assert_eq!(stem(name), None, "{name:?}");
        let asked = |place: usize| -> Option<String> {
            panic!("{name:?}: the program of entry {place} was asked for")
        };
        let refused = choose(&names(&MENU), name, 10, asked, |_| None).unwrap_err();
        assert_eq!(refused.code, ErrorCode::InvalidCommand, "{name:?}");
    }
    // Spaces around a name are not part of it, as for an app's name: core
    // hands a platform the name without them.
    assert_eq!(stem("charmap "), None);
    assert_eq!(stem(" charmap"), None);
}

#[test]
fn an_entry_of_that_whole_name_wins_and_no_program_is_asked_for() {
    let menu = [
        ("Character Map", Some("charmap.exe")),
        ("charmap", Some("other.exe")),
        ("Twin", Some("one.exe")),
        ("twin", Some("two.exe")),
    ];
    let asked = |place: usize| -> Option<String> { panic!("entry {place} was asked for") };
    assert_eq!(choose(&names(&menu), "CharMap", 10, asked, |_| None), Ok(1));
    assert_eq!(
        choose(&names(&menu), "Character Map", 10, asked, |_| None),
        Ok(0)
    );
    // Two entries of that name open nothing, as before, and it is not
    // looked for as a file name.
    let twice = choose(&names(&menu), "twin", 10, asked, |_| None).unwrap_err();
    assert_eq!(twice.code, ErrorCode::InvalidCommand);
    assert!(twice.message.starts_with("2 apps are called `twin`"));
}

#[test]
fn the_one_entry_whose_program_has_that_file_name_is_picked() {
    for name in ["charmap", "CharMap", "charmap.exe", "CHARMAP.EXE"] {
        assert_eq!(picked(name), Ok(0), "{name}");
    }
    assert_eq!(picked("psp"), Ok(7));
    // By its name it is the same entry.
    assert_eq!(picked("character map"), Ok(0));
}

#[test]
fn a_name_no_entry_and_no_entrys_program_has_opens_nothing_and_says_both_forms() {
    assert_eq!(picked("winver"), Err(neither("winver")));
    assert_eq!(picked("winver.exe"), Err(neither("winver.exe")));
    // A part of a program's file name is no file name.
    assert_eq!(picked("charma"), Err(neither("charma")));
    assert_eq!(picked("map.exe"), Err(neither("map.exe")));
    // A name longer than a file's name can be is compared like any other:
    // it is never made a path, so it has no error of its own.
    let long = "a".repeat(300);
    let (code, said) = picked(&long).unwrap_err();
    assert_eq!(code, ErrorCode::InvalidCommand);
    assert!(said.starts_with("no app is called `aaa"), "{said}");
}

#[test]
fn a_packaged_app_and_an_entry_with_no_program_file_are_never_found_by_a_file_name() {
    // `calc.exe`, `notepad.exe` and `services.msc` are files of Windows,
    // and no entry here starts a program of those names.
    for name in ["calc", "notepad.exe", "services.exe", "mmc"] {
        let (code, said) = picked(name).unwrap_err();
        assert_eq!(code, ErrorCode::InvalidCommand, "{name}");
        assert!(said.starts_with("no app is called"), "{name}: {said}");
    }
    // The answer still leads to the app by its name, where it is judged.
    let (_, said) = picked("calc").unwrap_err();
    assert!(said.ends_with(": \"Calculator\""), "{said}");
}

#[test]
fn a_file_name_several_entries_start_opens_nothing_and_lists_them() {
    let said = |listed| picked_message(pick_in(&MENU, "cmd", listed));
    assert_eq!(
        said(10),
        "2 apps have the program `cmd.exe`, and one of them is opened by its whole name, so \
         nothing was opened: \"Command Prompt\", \"Developer Command Prompt\""
    );
    assert!(
        said(1).ends_with(": \"Command Prompt\", and 1 more"),
        "{}",
        said(1)
    );
    assert!(said(0).ends_with("so nothing was opened"), "{}", said(0));
}

fn picked_message(picked: Result<usize, (ErrorCode, String)>) -> String {
    let (code, said) = picked.unwrap_err();
    assert_eq!(code, ErrorCode::InvalidCommand);
    said
}

/// An entry is found by its program only when its own name would open it,
/// and unasked: the file name is no way around the gate or around `pick`.
#[test]
fn an_entry_its_own_name_does_not_open_unasked_is_not_opened_by_its_program() {
    let menu = [
        // The gate asks about a name with a dot.
        ("Node.js", Some("node.exe")),
        ("Python 3.15", Some("python.exe")),
        // `open` reads these as an address and as a path, never as a name.
        ("Tools: Setup", Some("setup.exe")),
        ("Read/Write", Some("rw.exe")),
        // Two entries share this name, so it opens neither.
        ("Twin", Some("one.exe")),
        ("twin", Some("two.exe")),
    ];
    for (name, called) in [
        ("node", "Node.js"),
        ("python.exe", "Python 3.15"),
        ("setup", "Tools: Setup"),
        ("rw", "Read/Write"),
        ("one", "Twin"),
        ("two", "twin"),
    ] {
        let said = picked_message(pick_in(&menu, name, 10));
        let file = stem(name).unwrap();
        assert_eq!(
            said,
            format!(
                "the app whose program is `{file}.exe` is opened by its whole name only, so \
                 nothing was opened: \"{called}\""
            )
        );
    }
}

/// The names the Start menu shows are in the person's language, and the
/// file names of programs are not: what is found is the same.
#[test]
fn the_language_of_the_start_menu_changes_nothing() {
    let german = [
        ("Zeichentabelle", Some("charmap.exe")),
        ("Rechner", None),
        ("Editor", None),
        ("Eingabeaufforderung", Some("cmd.exe")),
    ];
    assert_eq!(pick_in(&german, "charmap", 10), Ok(0));
    assert_eq!(pick_in(&german, "cmd", 10), Ok(3));
    // No name holds the text, and no program of that name is found.
    assert_eq!(pick_in(&german, "calc", 10), Err(neither("calc")));
    assert_eq!(pick_in(&german, "notepad", 10), Err(neither("notepad")));
    assert_eq!(pick_in(&german, "winver", 10), Err(neither("winver")));
}

/// An app installed for the person and for the whole computer is listed
/// twice, under one name. That is one app, and only then.
#[test]
fn two_entries_of_one_name_that_start_the_same_program_are_one_app() {
    use crate::own_open::Program;

    let shown = ["Mail", "Chat", "Chat"];
    let chosen = |second: Option<(&str, &str)>| {
        let starts = |place: usize| {
            let (path, arguments) = if place == 1 {
                (r"C:\Apps\Chat.exe", "")
            } else {
                second?
            };
            let (path, arguments) = (path.to_owned(), arguments.to_owned());
            Some(Program { path, arguments })
        };
        choose(&shown, "chat", 10, |_| None, starts).map_err(|error| error.code)
    };
    assert_eq!(chosen(Some((r"c:\apps\chat.exe", ""))), Ok(1));
    for other in [
        Some((r"C:\Other\Chat.exe", "")),
        Some((r"C:\Apps\Chat.exe", "--beta")),
        None,
    ] {
        assert_eq!(chosen(other), Err(ErrorCode::InvalidCommand), "{other:?}");
    }
}
