//! The server as `run` starts it, with a scripted platform in place of the
//! one for this OS: which desktop the platform is asked for, and that what
//! was said of the watch window when it was made reaches `status`.

use offhand_core::config::Config;
use offhand_core::desktop::{Desktop, Shown};
use offhand_core::modes::Mode;
use serde_json::{Value, json};

use super::serve_session;
use super::test_client::{hello, request, text};
use crate::args::McpArgs;
use crate::test_desktop::desktop;

/// What `status` answers in a server started with `args` on the desktop
/// `chosen`, when `said` was said of its watch window and the platform
/// answers `shown_now` when asked; and the desktop the platform was for.
fn status(
    args: &McpArgs,
    chosen: Option<Desktop>,
    said: Option<Shown>,
    shown_now: bool,
) -> (String, Desktop) {
    let call = json!({ "name": "status", "arguments": {} });
    let input = format!("{}\n{}\n", hello(), request(1, "tools/call", call));
    let (mut input, mut output, mut asked) = (input.as_bytes(), Vec::new(), None);
    let served = serve_session(
        args,
        chosen,
        &Config::default(),
        (&mut input, &mut output),
        |_, on| {
            asked = Some(on);
            let mut platform = desktop();
            platform.set_shown(shown_now);
            Ok((Box::new(platform), said))
        },
        |_, _| false,
    );
    served.expect("the server serves until its input ends");
    let output = String::from_utf8(output).expect("the replies are text");
    let replies: Vec<Value> = output
        .lines()
        .map(|line| serde_json::from_str(line).expect("a reply is JSON"))
        .collect();
    let answer = text(&replies[1]).to_owned();
    (answer, asked.expect("the server asks for a platform"))
}

#[test]
fn status_is_told_what_was_said_of_the_watch_window_when_the_platform_was_made() {
    let background = McpArgs {
        mode: Some(Mode::Background),
        ..McpArgs::default()
    };
    let own = Some(Desktop::Own);
    // Turned off, and one that could not be made: said as it was.
    let (said, on) = status(&background, own, Some(Shown::Off), false);
    assert_eq!(on, Desktop::Own, "the platform is made for that desktop");
    assert!(said.contains(&Shown::Off.said()), "{said}");
    let failed = Shown::Failed("no window".to_owned());
    let (said, _) = status(&background, own, Some(failed.clone()), true);
    assert!(said.contains(&failed.said()), "{said}");
    // Still to come: a server that opened nothing asks for none.
    let (said, _) = status(&background, own, Some(Shown::AtFirstOpen), false);
    assert!(said.contains(&Shown::AtFirstOpen.said()), "{said}");
    // Made, and there when `status` asks; and made, and gone by then.
    let (said, _) = status(&background, own, Some(Shown::Yes), true);
    assert!(said.contains(&Shown::Yes.said()), "{said}");
    let (said, _) = status(&background, own, Some(Shown::Yes), false);
    assert!(said.contains(&Shown::Lost.said()), "{said}");
    assert!(!said.contains(&Shown::Yes.said()), "{said}");
    // On the person's desktop nothing is said of one.
    let (said, on) = status(&background, None, None, false);
    assert_eq!(on, Desktop::Person);
    assert!(!said.contains("shown this desktop"), "{said}");
    // A read-only server is a dry run, whatever desktop is named: the
    // platform it asks for is the person's.
    let read_only = McpArgs {
        read_only: true,
        ..McpArgs::default()
    };
    assert_eq!(status(&read_only, own, None, false).1, Desktop::Person);
}
