//! `open` of what the `[apps]` settings keep out, over entries of a test's
//! own.

use offhand_core::config::Apps;
use offhand_core::error::ErrorCode;
use offhand_core::platform::OpenTarget;

use super::resolve;
use crate::open_tests::Scratch;

/// Three apps: a browser that opens addresses, a file manager that opens
/// folders, and one that is started through `env`.
fn desktop(test: &str) -> Scratch {
    let scratch = Scratch::new(test);
    for program in ["web", "folders", "env"] {
        scratch.program(program);
    }
    let opens = |kind: &str| format!("MimeType={kind};");
    let web = opens("x-scheme-handler/https");
    scratch.entry(
        "web.desktop",
        &format!("Name=Web Browser\nExec=web %u\n{web}"),
    );
    let folder = opens("inode/directory");
    scratch.entry(
        "org.files.desktop",
        &format!("Name=Files\nExec=folders %U\n{folder}"),
    );
    scratch.entry("chat.desktop", "Name=Web Chat\nExec=env A=1 /opt/chat/talk");
    scratch
}

/// What `target` comes to while `hidden` and `only` are set: nothing, or the
/// error's code and message.
fn open(scratch: &mut Scratch, hidden: &[&str], only: &str, target: OpenTarget) -> String {
    scratch.places.apps = Apps {
        hidden: hidden.iter().map(|name| (*name).to_owned()).collect(),
        only: only.to_owned(),
    };
    match resolve(&target, 5, &scratch.places) {
        Ok(launch) => launch
            .program
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned(),
        Err(error) => {
            assert!(
                matches!(error.code, ErrorCode::Refused | ErrorCode::InvalidCommand),
                "{error}"
            );
            error.message
        }
    }
}

#[test]
fn an_app_is_kept_out_by_its_name_its_id_or_its_program() {
    let mut scratch = desktop("kept-app");
    let app = |name: &str| OpenTarget::App(name.to_owned());
    for hidden in ["web chat", "CHAT", "talk"] {
        let said = open(&mut scratch, &[hidden], "", app("Web Chat"));
        assert!(
            said.starts_with("`Web Chat` was not opened: the setting apps.hidden"),
            "{hidden}: {said}"
        );
        assert_eq!(open(&mut scratch, &[hidden], "", app("Web Browser")), "web");
    }
    // Its name is in no answer to another one.
    let said = open(&mut scratch, &["talk"], "", app("Web"));
    assert!(
        said.contains("`Web`") && said.contains("Web Browser"),
        "{said}"
    );
    assert!(!said.contains("Chat"), "{said}");
}

#[test]
fn only_the_one_app_is_opened() {
    let mut scratch = desktop("kept-only");
    let app = |name: &str| OpenTarget::App(name.to_owned());
    assert_eq!(open(&mut scratch, &[], "folders", app("Files")), "folders");
    let said = open(&mut scratch, &[], "folders", app("Web Browser"));
    assert!(said.contains("have the app `folders` only"), "{said}");
}

#[test]
fn an_address_or_a_folder_goes_to_no_app_that_is_kept_out() {
    let mut scratch = desktop("kept-handler");
    let folder = OpenTarget::Folder(scratch.at("data"));
    let address = || OpenTarget::Address("https://example.com".to_owned());
    assert_eq!(open(&mut scratch, &["folders"], "", address()), "web");
    assert_eq!(open(&mut scratch, &["web"], "", folder.clone()), "folders");
    let said = open(&mut scratch, &["web"], "", address());
    assert!(
        said.starts_with("`https://example.com` was not opened"),
        "{said}"
    );
    assert!(open(&mut scratch, &["Files"], "", folder).contains("apps.hidden"));
    assert!(open(&mut scratch, &[], "files", address()).contains("only"));
}
