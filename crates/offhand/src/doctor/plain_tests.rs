//! What the first start says of this computer.

use super::{ConfigFact, Facts, OsFacts, Report};

fn facts() -> Facts {
    Facts {
        config: ConfigFact::Defaults,
        stop_key: "esc".to_owned(),
        os: Some(OsFacts {
            screen: Ok(()),
            behind: Some(true),
            watch: Some(Ok(())),
            elevated: Some(false),
        }),
    }
}

#[test]
fn it_says_what_offhand_can_do_in_a_line_each() {
    assert_eq!(
        Report::of(&facts()).plain(),
        "  yes       read what your windows show\n\
         \u{20} yes       work in a window that stays behind yours\n\
         \u{20} yes       stop when you press its stop key (Esc twice, unless you changed it)\n"
    );
}

#[test]
fn what_does_not_work_comes_with_what_to_do() {
    let mut facts = facts();
    facts.config = ConfigFact::Bad("the file\nis broken".to_owned());
    if let Some(os) = &mut facts.os {
        os.screen = Err("no answer".to_owned());
        (os.behind, os.watch) = (None, None);
    }
    let shown = Report::of(&facts).plain();
    let lines: Vec<&str> = shown.lines().collect();
    assert!(lines[0].starts_with("  problem   the file"), "{shown}");
    assert!(
        lines[1].starts_with("            Correct the setting"),
        "{shown}"
    );
    assert_eq!(lines[2], "  no        read what your windows show");
    assert!(lines[3].ends_with("no answer"), "{shown}");
    assert!(
        lines[4].starts_with("            Restart the computer"),
        "{shown}"
    );
    // What waits on the line above says no more than that.
    assert_eq!(
        lines[5],
        "  not sure  work in a window that stays behind yours"
    );
    assert_eq!(lines.len(), 7, "{shown}");
}
