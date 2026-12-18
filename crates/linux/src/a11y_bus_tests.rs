//! Where the accessibility bus is looked for and what is reported of it,
//! against buses of the tests' own. None touches a bus of the session.

use offhand_core::error::{Error, ErrorCode};
use zbus::Variant;

use crate::a11y_bus::{Accessibility, Named, NoBus, open, probe};
use crate::bus_tests::{Fake, LIMIT, back, member, refuse};
use crate::tree_tests::app;

/// A session bus that says the accessibility bus is at `address`, or that
/// nothing provides one, and that accessibility is switched on or off, or
/// that nothing says.
fn session(test: &str, address: Option<String>, enabled: Option<bool>) -> Fake {
    Fake::start(test, move |call| match member(call).as_str() {
        // Nothing provides one: no connection holds the launcher's name,
        // and the bus has no program to start for it.
        "GetNameOwner" if address.is_none() => {
            refuse(call, "org.freedesktop.DBus.Error.NameHasNoOwner")
        }
        "StartServiceByName" => refuse(call, "org.freedesktop.DBus.Error.ServiceUnknown"),
        "GetAddress" => back(call, address.as_ref()?),
        "Get" => match enabled {
            Some(enabled) => back(call, &Variant::from(enabled)),
            None => refuse(call, "org.freedesktop.DBus.Error.UnknownProperty"),
        },
        _ => None,
    })
}

fn by_session(session: &Fake) -> Named {
    Named {
        session: Some(session.address()),
        ..Named::default()
    }
}

#[test]
fn the_bus_answers_and_the_sessions_switch_says_on_or_off() {
    let bus = app("answers", Vec::new());
    for (enabled, wanted) in [
        (Some(true), Accessibility::Answers),
        (Some(false), Accessibility::Off),
        // An older launcher has no switch to read.
        (None, Accessibility::Answers),
    ] {
        let session = session("switch", Some(bus.address()), enabled);
        assert_eq!(probe(&by_session(&session), LIMIT), wanted, "{enabled:?}");
    }
    assert!(bus.calls().iter().any(|call| call.ends_with("GetChildren")));

    // Named by the variable, the bus answers with no session bus at all.
    let alone = Named {
        variable: Some(bus.address()),
        ..Named::default()
    };
    assert_eq!(probe(&alone, LIMIT), Accessibility::Answers);
}

#[test]
fn the_variable_is_believed_before_the_property_and_that_before_the_session() {
    let (first, second, third) = (
        app("first", Vec::new()),
        app("second", Vec::new()),
        app("third", Vec::new()),
    );
    let session = session("order", Some(third.address()), Some(true));
    let mut named = Named {
        variable: Some(first.address()),
        property: Some(second.address()),
        ..by_session(&session)
    };
    let came = |bus: &Fake| !bus.calls().is_empty();
    open(&named, LIMIT).expect("the bus the variable names");
    assert!(came(&first) && !came(&second) && !came(&third) && !came(&session));
    named.variable = None;
    open(&named, LIMIT).expect("the bus the property names");
    assert!(came(&second) && !came(&third) && !came(&session));
    named.property = None;
    open(&named, LIMIT).expect("the bus the session bus names");
    assert!(came(&third) && came(&session));

    // With no variable for the session bus, it is the socket `bus` of the
    // folder XDG_RUNTIME_DIR names.
    let folder = session.address();
    let folder = folder.trim_start_matches("unix:path=");
    let folder = folder.trim_end_matches("/bus,guid=0123");
    let mut named = Named {
        runtime: Some(folder.to_owned()),
        ..Named::default()
    };
    open(&named, LIMIT).expect("the session bus of the runtime folder");
    // And when the variable says so in the words of an address.
    named.session = Some("unix:runtime=yes".to_owned());
    open(&named, LIMIT).expect("the session bus of the runtime folder");
    named.runtime = None;
    let Err(NoBus::Failed(refused)) = open(&named, LIMIT) else {
        panic!("a folder nothing names is taken");
    };
    assert_eq!(refused.code, ErrorCode::Unsupported);
}

#[test]
fn each_way_there_is_no_bus_is_told_apart() {
    let unset = probe(&Named::default(), LIMIT);
    let why = "neither DBUS_SESSION_BUS_ADDRESS nor XDG_RUNTIME_DIR is set";
    assert_eq!(unset, Accessibility::NoSessionBus(why.to_owned()));
    let nowhere = Named {
        session: Some("unix:path=/nowhere/offhand/bus".to_owned()),
        ..Named::default()
    };
    let found = probe(&nowhere, LIMIT);
    assert!(matches!(found, Accessibility::NoSessionBus(_)), "{found:?}");

    let bare = session("bare", None, None);
    let found = probe(&by_session(&bare), LIMIT);
    assert_eq!(found, Accessibility::NotInstalled);

    // The session bus names a bus that is not there, or one that never
    // answers.
    let nowhere = "unix:path=/nowhere/offhand/a11y".to_owned();
    let gone = session("gone", Some(nowhere), None);
    let found = probe(&by_session(&gone), LIMIT);
    assert!(matches!(found, Accessibility::Silent(_)), "{found:?}");
    let mute = Fake::start("mute", |_| None);
    let told = session("told", Some(mute.address()), Some(true));
    let Accessibility::Silent(error) = probe(&by_session(&told), LIMIT) else {
        panic!("a registry that never answers is no accessibility bus");
    };
    assert!(error.contains("no answer within 200 ms"), "{error}");
}

#[test]
fn a_read_with_no_bus_says_what_to_do() {
    let unsupported = |absent: NoBus, said: &str| {
        let error = Error::from(absent);
        assert_eq!(error.code, ErrorCode::Unsupported);
        assert!(error.message.contains(said), "{}", error.message);
    };
    unsupported(NoBus::NotInstalled, "install at-spi2-core");
    unsupported(
        NoBus::NoSession("refused".to_owned()),
        "no session bus says where the accessibility bus is: refused",
    );
    let io = Error::new(ErrorCode::Io, "late");
    assert_eq!(Error::from(NoBus::Failed(io.clone())), io);
}
