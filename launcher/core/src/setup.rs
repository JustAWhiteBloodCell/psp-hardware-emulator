//! The events of the setup and the page that shows them. See docs/launcher.md#setup

use crate::discs::Version;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// All steps in their sequence.
    Steps(Vec<Step>),
    Start(String),
    /// The step, the parts that are complete, and all parts.
    Progress(String, u64, u64),
    Done(String),
    Ask(Question),
    Error(Failure),
    /// The folder of the console.
    Ready(PathBuf),
    /// The answer to a check of an updater.
    Check(Updater),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Updater {
    pub firmware: Version,
    /// 6.61 needs the folder of an ARK-4 release, also if the person gave a correct one.
    pub needs_ark: bool,
    /// The names of the files that the folder of ARK-4 does not have.
    pub absent: Vec<String>,
    /// The reason why the emulator cannot start this firmware.
    pub refusal: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub id: String,
    pub text: String,
}

/// The tool waits for the answer, because it wants to use the network.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Question {
    pub text: String,
    pub address: String,
}

/// The reason why the setup stopped. The codes are in docs/setup-events.md.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failure {
    /// An error before the first step has no step.
    pub step: Option<String>,
    pub code: String,
    pub text: String,
    /// The person starts these commands and then tries again.
    pub commands: Vec<String>,
    /// Only `ark-files` has these names.
    pub absent: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Waits,
    /// Some steps tell which parts are complete.
    Works(Option<(u64, u64)>),
    Complete,
    Failed,
}

#[derive(Default)]
pub struct Setup {
    steps: Vec<(Step, Status)>,
    question: Option<Question>,
    failure: Option<Failure>,
    console: Option<PathBuf>,
}

impl Setup {
    pub fn apply(&mut self, event: Event) {
        match event {
            Event::Steps(steps) => {
                self.steps = steps
                    .into_iter()
                    .map(|step| (step, Status::Waits))
                    .collect();
            }
            Event::Start(step) => self.set(&step, Status::Works(None)),
            Event::Progress(step, done, all) => self.set(&step, Status::Works(Some((done, all)))),
            Event::Done(step) => self.set(&step, Status::Complete),
            Event::Ask(question) => self.question = Some(question),
            Event::Error(failure) => {
                if let Some(step) = &failure.step {
                    self.set(step, Status::Failed);
                }
                self.failure = Some(failure);
            }
            Event::Ready(folder) => self.console = Some(folder),
            // Only a check of an updater gives this event, and it has no steps.
            Event::Check(_) => {}
        }
    }

    pub fn answered(&mut self) {
        self.question = None;
    }

    pub fn steps(&self) -> &[(Step, Status)] {
        &self.steps
    }

    pub fn question(&self) -> Option<&Question> {
        self.question.as_ref()
    }

    pub fn failure(&self) -> Option<&Failure> {
        self.failure.as_ref()
    }

    pub fn console(&self) -> Option<&Path> {
        self.console.as_deref()
    }

    fn set(&mut self, id: &str, new: Status) {
        if let Some((_, status)) = self.steps.iter_mut().find(|(step, _)| step.id == id) {
            *status = new;
        }
    }
}
