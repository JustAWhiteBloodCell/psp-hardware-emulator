//! Runs small shell programs in the place of tools/start.py.

mod common;

use common::Folder;
use launcher_core::{
    setup::{Event, Question, Updater},
    setup_tool::{Error, Tool, check},
};
use std::process::Command;

/// The test format has one word for the event. The real reader is not part of this test.
fn read(line: &str) -> Option<Event> {
    let (event, value) = line.split_once(' ')?;
    match event {
        "start" => Some(Event::Start(value.to_owned())),
        "ready" => Some(Event::Ready(value.into())),
        "ask" => Some(Event::Ask(Question {
            text: value.to_owned(),
            address: String::new(),
        })),
        "updater" => Some(Event::Check(Updater {
            firmware: value.parse().ok()?,
            needs_ark: false,
            absent: Vec::new(),
            refusal: Some("too new".to_owned()),
        })),
        _ => None,
    }
}

fn shell(program: &str) -> Command {
    let mut command = Command::new("sh");
    command.args(["-c", program]);
    command
}

fn start(program: &str, folder: &Folder) -> Tool {
    Tool::start(shell(program), &folder.path().join("log"), read).unwrap()
}

#[test]
fn the_tool_gives_its_events_and_then_its_end() {
    let folder = Folder::new();
    let mut tool = start("echo start keys; echo ready /a", &folder);
    assert_eq!(
        tool.next_event().unwrap(),
        Some(Event::Start("keys".to_owned()))
    );
    assert!(matches!(tool.next_event(), Ok(Some(Event::Ready(..)))));
    assert_eq!(tool.next_event().unwrap(), None);
}

#[test]
fn the_tool_gets_the_answer() {
    let folder = Folder::new();
    let mut tool = start("echo ask network; read -r a; echo \"start $a\"", &folder);
    assert!(matches!(tool.next_event(), Ok(Some(Event::Ask(_)))));
    tool.answer(true).unwrap();
    assert_eq!(
        tool.next_event().unwrap(),
        Some(Event::Start(r#"{"answer": "yes"}"#.to_owned()))
    );
}

#[test]
fn a_line_that_is_no_event_is_an_error_and_not_silent() {
    let folder = Folder::new();
    let mut tool = start("echo Traceback", &folder);
    let Err(Error::Line(line)) = tool.next_event() else {
        panic!("the line must be an error");
    };
    assert_eq!(line, "Traceback");
}

/// A crash of the tool sends no event. The person must see the reason.
#[test]
fn an_end_without_success_gives_the_log() {
    let folder = Folder::new();
    let mut tool = start("echo start keys; echo the reason >&2; exit 3", &folder);
    tool.next_event().unwrap();
    let Err(Error::Ended(log)) = tool.next_event() else {
        panic!("the end must be an error");
    };
    assert_eq!(log, "the reason\n");
}

#[test]
fn the_person_can_stop_the_tool() {
    let folder = Folder::new();
    let mut tool = start(
        "trap 'exit 1' TERM; echo start keys; while :; do sleep 0.01; done",
        &folder,
    );
    tool.next_event().unwrap();
    let stopper = tool.stopper();
    stopper.stop().unwrap();
    assert!(matches!(tool.next_event(), Err(Error::Stopped)));
    // The program does not exist now, so a second click has no effect.
    stopper.stop().unwrap();
}

#[test]
fn a_program_that_does_not_exist_is_an_error() {
    let folder = Folder::new();
    let result = Tool::start(Command::new("/absent"), &folder.path().join("log"), read);
    assert!(matches!(result, Err(Error::Io(_))));
}

#[test]
fn a_check_tells_if_the_emulator_can_start_the_updater() {
    let folder = Folder::new();
    let log = folder.path().join("log");
    let updater = check(shell("echo updater 6.60"), &log, read).unwrap();
    assert_eq!(updater.firmware.to_string(), "6.60");
    assert_eq!(updater.refusal.as_deref(), Some("too new"));
    assert!(matches!(
        check(shell("exit 1"), &log, read),
        Err(Error::Ended(_))
    ));
}
