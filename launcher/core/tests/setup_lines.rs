//! Lines in the format of tools/start.py. See docs/launcher.md#setup

use launcher_core::{
    setup::{Event, Failure, Question, Step},
    setup_lines::read,
};

fn name(text: &str) -> String {
    text.to_owned()
}

#[test]
fn each_line_of_the_tool_is_an_event() {
    let lines = [
        (
            r#"{"event": "steps", "steps": [{"id": "keys", "text": "Get the keys"}]}"#,
            Event::Steps(vec![Step {
                id: name("keys"),
                text: name("Get the keys"),
            }]),
        ),
        (
            r#"{"event": "start", "step": "keys"}"#,
            Event::Start(name("keys")),
        ),
        (
            r#"{"event": "done", "step": "keys"}"#,
            Event::Done(name("keys")),
        ),
        (
            r#"{"event": "progress", "step": "nand", "done": 3, "of": 9}"#,
            Event::Progress(name("nand"), 3, 9),
        ),
        (
            r#"{"event": "ask", "id": "network", "text": "Get it?", "address": "https://a.org"}"#,
            Event::Ask(Question {
                text: name("Get it?"),
                address: name("https://a.org"),
            }),
        ),
        (
            r#"{"event": "ready", "console": "/a b"}"#,
            Event::Ready("/a b".into()),
        ),
    ];
    for (line, event) in lines {
        assert_eq!(read(line), Some(event), "{line}");
    }
}

fn failure(line: &str) -> Failure {
    match read(line) {
        Some(Event::Error(failure)) => failure,
        event => panic!("{event:?}"),
    }
}

#[test]
fn an_error_tells_the_commands_and_can_have_no_step() {
    let absent = failure(
        r#"{"event": "error", "step": "programs", "code": "absent-programs", "text": "T",
            "commands": ["a 1", "b 2"]}"#,
    );
    assert_eq!(absent.step.as_deref(), Some("programs"));
    assert_eq!(
        (absent.code, absent.text),
        (name("absent-programs"), name("T"))
    );
    assert_eq!(absent.commands, ["a 1", "b 2"]);
    let no_file = failure(
        r#"{"event": "error", "step": null, "code": "no-file", "text": "T", "commands": []}"#,
    );
    assert_eq!(no_file.step, None);
    assert_eq!(no_file.commands, [""; 0]);
    let ark = failure(
        r#"{"event": "error", "step": null, "code": "ark-files", "text": "T", "commands": [],
            "absent": ["A"]}"#,
    );
    assert_eq!(ark.absent, ["A"]);
}

#[test]
fn a_check_has_a_reason_only_if_the_firmware_cannot_start() {
    let check = |line| match read(line) {
        Some(Event::Check(check)) => (check.firmware.to_string(), check.absent, check.refusal),
        event => panic!("{event:?}"),
    };
    let good = r#"{"event": "check", "version": "2.50", "can_start": true, "reason": null,
                   "needs_ark": false, "absent": []}"#;
    assert_eq!(check(good), (name("2.50"), vec![], None));
    let bad = r#"{"event": "check", "version": "6.60", "can_start": false, "reason": "R",
                  "needs_ark": false, "absent": []}"#;
    assert_eq!(check(bad), (name("6.60"), vec![], Some(name("R"))));
    let ark = r#"{"event": "check", "version": "6.61", "can_start": false, "reason": "R",
                  "needs_ark": true, "absent": ["A", "B"]}"#;
    assert_eq!(
        check(ark),
        (name("6.61"), vec![name("A"), name("B")], Some(name("R")))
    );
}

/// The app then shows the line to the person.
#[test]
fn an_incomplete_or_unknown_line_is_no_event() {
    for line in [
        "",
        "Traceback",
        "[]",
        r#"{"event": "new"}"#,
        r#"{"event": "start"}"#,
        r#"{"event": "ask", "id": "new", "text": "T", "address": "A"}"#,
        r#"{"event": "progress", "step": "nand", "done": -1, "of": 9}"#,
        r#"{"event": "steps", "steps": [{"id": "keys"}]}"#,
        r#"{"event": "check", "version": "2.50", "can_start": false, "reason": null, "needs_ark": false, "absent": []}"#,
        r#"{"event": "check", "version": "2.50", "can_start": true, "reason": null}"#,
        r#"{"event": "error", "step": null, "code": "ark-files", "text": "T", "commands": []}"#,
    ] {
        assert_eq!(read(line), None, "{line}");
    }
}
