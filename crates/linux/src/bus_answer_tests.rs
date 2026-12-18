//! Calls and their answers, against the fake bus of `bus_tests`: which
//! message is the answer to a call, and which is dropped.

use std::io::Write;
use std::num::NonZeroU32;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::sleep;
use std::time::Duration;

use offhand_core::error::ErrorCode;
use zbus::message::Message;

use crate::bus::{Bus, DAEMON, read};
use crate::bus_tests::{Fake, LIMIT, OWNER, back, ended, member, refuse};

/// A connection of the bus that was not called.
const OTHER: &str = ":1.99";

/// The text `call` holds.
fn text(call: &Message) -> Option<String> {
    call.body().deserialize::<String>().ok()
}

/// A bus that echoes the text of `Echo`, refuses `Refuse` and never
/// answers anything else.
fn echo(test: &str) -> Fake {
    Fake::start(test, |call| match member(call).as_str() {
        "Echo" => back(call, &text(call)?),
        "Refuse" => refuse(call, "org.example.No"),
        _ => None,
    })
}

/// The call of `member` with `text`, to `to`.
fn call(bus: &mut Bus, to: &str, member: &str, text: &str) -> Message {
    let call = bus.method(to, "/a", "org.example.I", member, &text);
    call.expect("a call")
}

#[test]
fn calls_sent_at_once_are_answered_each_in_its_place() {
    let fake = echo("order");
    let mut bus = Bus::open(&fake.door(), LIMIT).expect("the bus takes the connection");
    // More than go out at once, with a refusal among them.
    let mut calls = Vec::new();
    for number in 0..250 {
        let member = if number == 7 { "Refuse" } else { "Echo" };
        let text = number.to_string();
        calls.push(bus.method(DAEMON, "/a", "org.example.I", member, &text));
    }
    let calls: Vec<Message> = calls.into_iter().map(Result::unwrap).collect();
    let answers = bus.answers(&calls).expect("every call is answered");
    assert_eq!(answers.len(), 250);
    for (number, answer) in answers.iter().enumerate() {
        if number == 7 {
            let refusal = answer.as_ref().expect_err("a refusal");
            assert_eq!(refusal.name, "org.example.No");
            assert_eq!(refusal.words, "refused");
            assert_eq!(read::<String>(answer), None);
        } else {
            assert_eq!(read::<String>(answer), Some(number.to_string()));
            assert_eq!(read::<u32>(answer), None, "a text is no number");
        }
    }
    let hello = format!("{DAEMON} /org/freedesktop/DBus Hello");
    assert_eq!(fake.calls()[0], hello);
    assert_eq!(bus.answers(&[]).expect("nothing to wait for").len(), 0);
}

#[test]
fn a_name_d_bus_does_not_allow_is_an_error_and_not_a_panic() {
    let fake = echo("names");
    let mut bus = Bus::open(&fake.door(), LIMIT).expect("the bus takes the connection");
    for (to, path, member) in [
        ("", "/a", "Echo"),
        (DAEMON, "no path", "Echo"),
        (DAEMON, "/a", ""),
    ] {
        let built = bus.method(to, path, "org.example.I", member, &());
        assert_eq!(built.expect_err("no such name").code, ErrorCode::Io);
    }
}

#[test]
fn a_bus_that_stops_answering_ends_the_call_at_the_limit() {
    let fake = echo("silent");
    let door = fake.door();
    let (failed, took) = ended(move || {
        let mut bus = Bus::open(&door, LIMIT).expect("the bus takes the connection");
        let members = ["Echo", "Sleep", "Echo"];
        let calls = members.map(|member| call(&mut bus, DAEMON, member, "text"));
        bus.answers(&calls).expect_err("one call is never answered")
    });
    assert_eq!(failed.code, ErrorCode::Io);
    let silent = "no answer within 200 ms (limits.request_millis)";
    assert!(failed.message.contains(silent), "{}", failed.message);
    assert!(took >= LIMIT && took < LIMIT * 10, "{took:?}");
}

/// A bus that never answers `call` and sends, by what was asked, an answer
/// a byte at a time, signals without end, or the head of a message that
/// says it is 100 MiB long.
fn unending(call: &Message, to: &mut dyn Write) -> Option<Message> {
    match member(call).as_str() {
        "Drip" => {
            let answer = back(call, &"slow".repeat(10_000))?;
            for byte in answer.data().bytes() {
                to.write_all(&[*byte]).ok()?;
                sleep(Duration::from_millis(5));
            }
            None
        }
        "Flood" => {
            let signal = Message::signal("/a", "org.example.I", "Changed").sender(OWNER);
            let signal = signal.build(&"again and again").ok()?;
            loop {
                to.write_all(signal.data().bytes()).ok()?;
            }
        }
        "Huge" => {
            // A method return, low byte first, of the protocol's version 1,
            // then the length of its body, its number and no header field.
            let mut head = vec![b'l', 2, 0, 1];
            for number in [100_u32 << 20, 1, 0] {
                head.extend(number.to_le_bytes());
            }
            to.write_all(&head).ok()?;
            None
        }
        _ => None,
    }
}

#[test]
fn a_bus_that_drips_floods_or_sends_too_much_ends_the_call_at_the_limit() {
    for kind in ["Drip", "Flood", "Huge"] {
        let fake = Fake::raw("unending", unending);
        let door = fake.door();
        let (failed, took) = ended(move || {
            let mut bus = Bus::open(&door, LIMIT).expect("the bus takes the connection");
            let call = call(&mut bus, OWNER, kind, "text");
            bus.answers(&[call]).expect_err("no answer comes")
        });
        assert_eq!(failed.code, ErrorCode::Io, "{kind}");
        let said = &failed.message;
        if kind == "Huge" {
            // 100 MiB and the 16 bytes that say so, refused and not waited
            // out: the words are not those of a wait that ended.
            assert!(said.contains("a message of 104857616 bytes"), "{said}");
            assert!(took < LIMIT * 10, "{took:?}");
        } else {
            let silent = "no answer within 200 ms (limits.request_millis)";
            assert!(said.contains(silent), "{kind}: {said}");
            assert!(took >= LIMIT && took < LIMIT * 10, "{kind}: {took:?}");
        }
    }
}

/// What a bus hands a connection beside the answer to `call`: a signal,
/// an answer to a call nobody made, and an answer and a refusal that
/// another connection sent under the number of the call.
fn noise(call: &Message) -> Vec<Message> {
    let header = call.header();
    let serial = call.primary_header().serial_num().get();
    let signal = Message::signal("/a", "org.example.I", "Changed").sender(OWNER);
    let unasked = Message::method_return(&header)
        .reply_serial(NonZeroU32::new(serial + 1000))
        .sender(OWNER);
    let forged = Message::method_return(&header).sender(OTHER);
    let refused = Message::error(&header, "org.example.No").sender(OTHER);
    let noise = [signal, unasked, forged, refused];
    let built = noise.map(|message| message.build(&"not the answer"));
    built.into_iter().map(Result::unwrap).collect()
}

#[test]
fn only_what_the_called_connection_says_to_the_call_is_its_answer() {
    let fake = Fake::raw("noise", |call, to| {
        if member(call) != "Echo" {
            return None;
        }
        for message in noise(call) {
            to.write_all(message.data().bytes()).ok()?;
        }
        back(call, &text(call)?)
    });
    let mut bus = Bus::open(&fake.door(), LIMIT).expect("the bus takes the connection");
    // To the bus, to a connection by its own name, and by a name it holds.
    for to in [DAEMON, OWNER, "org.example.Named"] {
        let calls = ["one", "two"].map(|text| call(&mut bus, to, "Echo", text));
        let answers = bus.answers(&calls).expect("every call is answered");
        let said: Vec<_> = answers.iter().map(read::<String>).collect();
        let wanted = ["one", "two"].map(|text| Some(text.to_owned()));
        assert_eq!(said, wanted, "{to}");
    }
    let asked = format!("{DAEMON} /org/freedesktop/DBus GetNameOwner");
    let times = fake.calls().iter().filter(|call| **call == asked).count();
    assert_eq!(times, 1, "the holder of a name is asked for once");
}

#[test]
fn an_answer_that_only_another_connection_gives_is_waited_out() {
    let fake = Fake::raw("forged", |call, to| {
        let forged = Message::method_return(&call.header()).sender(OTHER);
        let forged = forged.build(&"forged").ok()?;
        to.write_all(forged.data().bytes()).ok()?;
        None
    });
    let door = fake.door();
    let (failed, took) = ended(move || {
        let mut bus = Bus::open(&door, LIMIT).expect("the bus takes the connection");
        let call = call(&mut bus, OWNER, "Echo", "text");
        bus.answers(&[call]).expect_err("it never answers")
    });
    assert_eq!(failed.code, ErrorCode::Io);
    assert!(took >= LIMIT && took < LIMIT * 10, "{took:?}");
}

#[test]
fn answers_in_another_order_go_to_their_calls_and_the_first_one_counts() {
    // The last call is answered first, and the first one twice.
    let held = Mutex::new(Vec::new());
    let fake = Fake::raw("turned", move |call, to| {
        let said = text(call)?;
        let mut held = held.lock().ok()?;
        if said != "three" {
            held.push(call.clone());
            return None;
        }
        let [one, two] = &held[..] else {
            return None;
        };
        for answer in [back(call, &said), back(one, &"one"), back(one, &"again")] {
            to.write_all(answer?.data().bytes()).ok()?;
        }
        back(two, &"two")
    });
    let mut bus = Bus::open(&fake.door(), LIMIT).expect("the bus takes the connection");
    let texts = ["one", "two", "three"];
    let calls = texts.map(|text| call(&mut bus, OWNER, "Echo", text));
    let answers = bus.answers(&calls).expect("every call is answered");
    let said: Vec<_> = answers.iter().map(read::<String>).collect();
    assert_eq!(said, texts.map(|text| Some(text.to_owned())));
}

#[test]
fn the_bus_answers_for_a_connection_that_is_gone() {
    let fake = Fake::start("gone", |call| {
        let name = "org.freedesktop.DBus.Error.ServiceUnknown";
        let error = Message::error(&call.header(), name).sender(DAEMON);
        error.build(&"no such connection").ok()
    });
    let mut bus = Bus::open(&fake.door(), LIMIT).expect("the bus takes the connection");
    let call = call(&mut bus, OTHER, "Echo", "text");
    let answers = bus.answers(&[call]).expect("the bus answers");
    let refusal = answers[0].as_ref().expect_err("a refusal");
    assert_eq!(refusal.name, "org.freedesktop.DBus.Error.ServiceUnknown");
    assert_eq!(refusal.words, "no such connection");
}

#[test]
fn a_name_no_connection_holds_is_started_or_refused_by_the_bus() {
    // Nothing holds the name until the bus is asked to start its program.
    let started = AtomicBool::new(false);
    let fake = Fake::start("started", move |call| match member(call).as_str() {
        "GetNameOwner" if !started.load(Ordering::SeqCst) => {
            refuse(call, "org.freedesktop.DBus.Error.NameHasNoOwner")
        }
        "StartServiceByName" => {
            let (name, _) = call.body().deserialize::<(String, u32)>().ok()?;
            if name == "org.example.None" {
                return refuse(call, "org.freedesktop.DBus.Error.ServiceUnknown");
            }
            started.store(true, Ordering::SeqCst);
            back(call, &1_u32)
        }
        "Echo" => back(call, &text(call)?),
        _ => None,
    });
    let mut bus = Bus::open(&fake.door(), LIMIT).expect("the bus takes the connection");
    let none = call(&mut bus, "org.example.None", "Echo", "text");
    let answers = bus.answers(&[none]).expect("the bus answers");
    let refusal = answers[0].as_ref().expect_err("a refusal");
    assert_eq!(refusal.name, "org.freedesktop.DBus.Error.ServiceUnknown");
    let sent = |name: &str| fake.calls().iter().any(|call| call.starts_with(name));
    assert!(!sent("org.example.None"), "a call nothing answers is sent");

    let named = call(&mut bus, "org.example.Named", "Echo", "text");
    let answers = bus.answers(&[named]).expect("the program answers");
    assert_eq!(read::<String>(&answers[0]), Some("text".to_owned()));
    assert!(sent("org.example.Named"));
}
