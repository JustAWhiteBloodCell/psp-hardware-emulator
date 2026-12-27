//! The state of the setup page after each event.

use launcher_core::setup::{Event, Failure, Question, Setup, Status, Step};

fn step(id: &str) -> Step {
    Step {
        id: id.to_owned(),
        text: format!("Make {id}"),
    }
}

fn started() -> Setup {
    let mut setup = Setup::default();
    setup.apply(Event::Steps(vec![step("keys"), step("nand")]));
    setup
}

fn statuses(setup: &Setup) -> Vec<Status> {
    setup.steps().iter().map(|(_, status)| *status).collect()
}

fn name(text: &str) -> String {
    text.to_owned()
}

#[test]
fn the_steps_wait_then_work_then_are_complete() {
    let mut setup = started();
    assert_eq!(statuses(&setup), [Status::Waits, Status::Waits]);
    setup.apply(Event::Start(name("keys")));
    assert_eq!(statuses(&setup), [Status::Works(None), Status::Waits]);
    setup.apply(Event::Done(name("keys")));
    setup.apply(Event::Start(name("nand")));
    setup.apply(Event::Progress(name("nand"), 3, 9));
    assert_eq!(
        statuses(&setup),
        [Status::Complete, Status::Works(Some((3, 9)))]
    );
}

#[test]
fn a_question_stays_until_the_answer() {
    let mut setup = started();
    let question = Question {
        address: name("https://example.org"),
        text: name("The keys are there"),
    };
    setup.apply(Event::Ask(question.clone()));
    assert_eq!(setup.question(), Some(&question));
    setup.answered();
    assert_eq!(setup.question(), None);
}

#[test]
fn a_failure_shows_at_its_step() {
    let mut setup = started();
    setup.apply(Event::Start(name("keys")));
    let failure = Failure {
        step: Some(name("keys")),
        code: name("no-network"),
        text: name("The computer is not online."),
        commands: Vec::new(),
        absent: Vec::new(),
    };
    setup.apply(Event::Error(failure.clone()));
    assert_eq!(statuses(&setup), [Status::Failed, Status::Waits]);
    assert_eq!(setup.failure(), Some(&failure));
}

#[test]
fn the_end_gives_the_console() {
    let mut setup = started();
    assert!(setup.console().is_none());
    setup.apply(Event::Ready("/consoles/a".into()));
    assert_eq!(setup.console().unwrap().to_str(), Some("/consoles/a"));
}

/// A newer tool can have more steps. The page then still tells the truth about the known ones.
#[test]
fn an_event_for_an_unknown_step_changes_nothing() {
    let mut setup = started();
    setup.apply(Event::Start(name("new")));
    assert_eq!(statuses(&setup), [Status::Waits, Status::Waits]);
}
