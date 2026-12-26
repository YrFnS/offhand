//! What one process says of a yes given ahead is what another reads.

use super::{Ahead, MadeBy, WindowHandle};

const WINDOW: WindowHandle = WindowHandle(7);

fn yes(site: Option<&str>) -> Ahead {
    Ahead {
        window: WINDOW,
        by: MadeBy::Process { id: 4, started: 9 },
        site: site.map(str::to_owned),
    }
}

#[test]
fn what_is_told_is_read_back() {
    for site in [
        None,
        Some("https://chat.example"),
        Some("file:///C:/a b/é.html"),
    ] {
        let told = yes(site).told().unwrap();
        assert_eq!(Ahead::read(WINDOW, &told), Some(yes(site)), "{told:?}");
    }
}

#[test]
fn nothing_else_is_a_yes() {
    let told = yes(Some("https://chat.example")).told().unwrap();
    for wrong in [
        "",
        "\n",
        "4 9\n",
        "4 x none\n",
        "x 9 none\n",
        "4 9 none",
        "4 9 any\n",
    ] {
        assert_eq!(Ahead::read(WINDOW, wrong), None, "{wrong:?}");
    }
    for cut in 0..told.len() {
        assert_eq!(Ahead::read(WINDOW, &told[..cut]), None, "{cut}");
    }
    for by in [MadeBy::Unknown, MadeBy::Gone] {
        assert_eq!(Ahead { by, ..yes(None) }.told(), None);
    }
}
