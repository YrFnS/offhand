//! What the agent's own desktop remembers of the names `open` was given.

use super::opened::Opened;

#[test]
fn an_app_is_found_by_the_name_it_was_opened_by_as_open_reads_a_name() {
    let opened = Opened::default();
    assert_eq!(opened.app("Character Map"), None, "nothing was opened");
    opened.note("Character Map", r"C:\Windows\system32\charmap.exe");
    opened.note("System Information", r"C:\Windows\system32\msinfo32.exe");
    for name in ["Character Map", "character map", " CHARACTER MAP "] {
        assert_eq!(opened.app(name).as_deref(), Some("charmap"), "{name:?}");
    }
    let other = opened.app("System Information");
    assert_eq!(other.as_deref(), Some("msinfo32"));
    // A part of a name opens nothing, so it finds nothing either.
    assert_eq!(opened.app("Character"), None);
}

#[test]
fn names_that_started_one_program_find_neither_app() {
    let opened = Opened::default();
    let shell = r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe";
    opened.note("Windows PowerShell", shell);
    opened.note("windows powershell", shell);
    let once = opened.app("Windows PowerShell");
    assert_eq!(once.as_deref(), Some("powershell"), "one name, twice");
    // The window that is there may be the other one's.
    opened.note("Developer PowerShell", r"C:\elsewhere\PowerShell.exe");
    assert_eq!(opened.app("Windows PowerShell"), None);
    assert_eq!(opened.app("Developer PowerShell"), None);
}

#[test]
fn what_started_last_says_whether_it_is_the_only_one_and_has_ended() {
    let opened = Opened::default();
    assert_eq!(opened.started(None), None, "nothing was started");
    // This process runs, and no process ever has the id 1.
    opened.begun(r"C:\one\first.exe", std::process::id());
    let first = opened.started(None).unwrap();
    assert_eq!(first.app, "first");
    assert!(first.alone && !first.ended);
    opened.note("Other", r"C:\two\second.exe");
    opened.begun(r"C:\two\second.exe", 1);
    let second = opened.started(None).unwrap();
    assert_eq!(second.app, "second");
    assert!(!second.alone && second.ended);
    assert_eq!(opened.started(Some("other")), Some(second));
    assert_eq!(opened.started(Some("first")), None, "no name opened it");
}

#[test]
fn a_name_stands_for_the_program_it_started_last() {
    let opened = Opened::default();
    opened.note("Editor", r"C:\one\first.exe");
    opened.note("editor", r"C:\two\second.exe");
    assert_eq!(opened.app("Editor").as_deref(), Some("second"));
}
