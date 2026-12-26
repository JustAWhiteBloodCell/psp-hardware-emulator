//! Runs tools/start.py and gives its events. See docs/launcher.md#setup

use crate::setup::{Event, Updater};
use std::{
    fmt,
    fs::{self, File},
    io::{self, BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    sync::{Arc, Mutex, PoisonError},
};

/// Changes one line of the tool into an event.
pub type ReadLine = fn(&str) -> Option<Event>;

#[derive(Debug)]
pub enum Error {
    /// The tool wrote a line that is no event.
    Line(String),
    /// The tool stopped without an event for the reason. This is its other output.
    Ended(String),
    Stopped,
    Io(io::Error),
}

pub struct Tool {
    child: Child,
    lines: BufReader<ChildStdout>,
    answers: ChildStdin,
    log: PathBuf,
    read: ReadLine,
    state: Arc<Mutex<State>>,
    explained: bool,
}

/// A different thread can stop the tool while `next_event` waits.
#[derive(Clone)]
pub struct Stopper(Arc<Mutex<State>>);

enum State {
    Runs(u32),
    Stopped,
    Ended,
}

impl Tool {
    /// The output for the errors goes to `log`.
    pub fn start(mut command: Command, log: &Path, read: ReadLine) -> Result<Self, Error> {
        command.stdin(Stdio::piped()).stdout(Stdio::piped());
        let mut child = command.stderr(File::create(log)?).spawn()?;
        let absent = || io::Error::other("the tool has no input or output");
        let answers = child.stdin.take().ok_or_else(absent)?;
        let lines = BufReader::new(child.stdout.take().ok_or_else(absent)?);
        Ok(Self {
            state: Arc::new(Mutex::new(State::Runs(child.id()))),
            child,
            lines,
            answers,
            log: log.to_owned(),
            read,
            explained: false,
        })
    }

    /// Waits for the next event. After the last one, this gives `None`.
    pub fn next_event(&mut self) -> Result<Option<Event>, Error> {
        let mut line = String::new();
        if self.lines.read_line(&mut line)? == 0 {
            return self.end().map(|()| None);
        }
        let line = line.trim_end();
        let event = (self.read)(line).ok_or_else(|| Error::Line(line.to_owned()))?;
        self.explained |= matches!(event, Event::Error(_));
        Ok(Some(event))
    }

    pub fn answer(&mut self, yes: bool) -> Result<(), Error> {
        let answer: &[u8] = if yes {
            br#"{"answer": "yes"}"#
        } else {
            br#"{"answer": "no"}"#
        };
        self.answers.write_all(answer)?;
        self.answers.write_all(b"\n")?;
        Ok(self.answers.flush()?)
    }

    pub fn stopper(&self) -> Stopper {
        Stopper(Arc::clone(&self.state))
    }

    /// The system can use the number of the program again only after `wait`.
    fn end(&mut self) -> Result<(), Error> {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let status = self.child.wait()?;
        let old = std::mem::replace(&mut *state, State::Ended);
        if matches!(old, State::Stopped) {
            Err(Error::Stopped)
        } else if status.success() || self.explained {
            Ok(())
        } else {
            let log = fs::read(&self.log)?;
            Err(Error::Ended(String::from_utf8_lossy(&log).into_owned()))
        }
    }
}

/// A person who closes the page does not leave a program behind.
impl Drop for Tool {
    fn drop(&mut self) {
        if let Err(error) = self.stopper().stop().and_then(|()| Ok(self.child.wait()?)) {
            eprintln!("warning: the setup possibly continues: {error}");
        }
    }
}

impl Stopper {
    /// Asks the tool to end. It removes its incomplete files first.
    pub fn stop(&self) -> Result<(), Error> {
        let mut state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let State::Runs(id) = *state {
            // The standard library can only stop a program immediately.
            Command::new("kill").arg(id.to_string()).status()?;
            *state = State::Stopped;
        }
        Ok(())
    }
}

/// Runs the tool for one answer about an updater.
pub fn check(command: Command, log: &Path, read: ReadLine) -> Result<Updater, Error> {
    let mut tool = Tool::start(command, log, read)?;
    let mut updater = None;
    while let Some(event) = tool.next_event()? {
        if let Event::Check(answer) = event {
            updater = Some(answer);
        }
    }
    updater.ok_or_else(|| Error::Ended(String::new()))
}

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Line(line) => write!(f, "The setup gave an unknown answer: {line}"),
            Self::Ended(_) => write!(f, "The setup stopped, and it did not tell the reason."),
            Self::Stopped => write!(f, "You stopped the setup. You can start it again."),
            Self::Io(error) => write!(f, "The setup cannot start: {error}"),
        }
    }
}

impl std::error::Error for Error {}
