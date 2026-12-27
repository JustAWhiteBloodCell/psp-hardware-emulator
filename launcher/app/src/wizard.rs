//! The state of the setup of one console. See docs/launcher.md#setup

use crate::app::{Launcher, Page};
use gpui::{AppContext, Context, SharedString};
use launcher_core::{
    ark,
    consoles::Console,
    discs::Version,
    setup::{Event, Setup, Updater},
    setup_lines,
    setup_tool::{self, Error, Stopper, Tool},
};
use std::{
    fs,
    path::{Path, PathBuf},
};

/// The person needs only the end of a long text.
const DETAIL_LINES: usize = 30;

pub struct Wizard {
    /// A setup that stopped continues in its folder.
    pub(crate) console: Option<String>,
    pub(crate) step: WizardStep,
    pub(crate) updater: Option<PathBuf>,
    /// The folder of an ARK-4 release, only for the present updater.
    pub(crate) ark: Option<PathBuf>,
    /// Only the task with this number can change the wizard. Each new file gets a new number.
    id: u64,
}

pub enum WizardStep {
    /// The text tells why the last file is not possible.
    SelectFile(Option<SharedString>),
    /// 6.61 needs a folder of ARK-4. The text tells why the last one is not possible.
    SelectArk(Option<SharedString>),
    ReadsFile,
    Works(Box<Work>),
}

#[derive(Default)]
pub struct Work {
    pub(crate) setup: Setup,
    /// The end without an event for the reason.
    pub(crate) end: Option<SharedString>,
    /// The text of the started programs, after an error.
    pub(crate) details: Option<SharedString>,
    pub(crate) shows_details: bool,
    /// The tool, while it waits for an answer.
    asks: Option<Tool>,
    stopper: Option<Stopper>,
}

impl Work {
    pub(crate) fn is_stopped(&self) -> bool {
        self.end.is_some() || self.setup.failure().is_some()
    }
}

impl Wizard {
    pub(crate) fn is_complete(&self) -> bool {
        matches!(&self.step, WizardStep::Works(work) if work.setup.console().is_some())
    }

    pub(crate) fn has_ark(&self) -> bool {
        self.ark.is_some()
    }

    fn work(&mut self) -> Option<&mut Work> {
        match &mut self.step {
            WizardStep::Works(work) => Some(work),
            WizardStep::SelectFile(_) | WizardStep::SelectArk(_) | WizardStep::ReadsFile => None,
        }
    }
}

impl Launcher {
    /// With a name, this continues the setup of that console.
    pub fn open_wizard(&mut self, console: Option<String>, cx: &mut Context<'_, Self>) {
        self.stop_setup();
        let updater = console.as_ref().and_then(|name| self.store.updater(name));
        let ark = console.as_ref().and_then(|name| self.store.ark(name));
        self.wizard = Some(Wizard {
            console,
            step: WizardStep::SelectFile(None),
            updater: None,
            ark: None,
            id: 0,
        });
        self.show(Page::Setup);
        if let Some(updater) = updater {
            self.examine(&updater, ark, cx);
        }
    }

    pub(crate) fn close_wizard(&mut self) {
        self.stop_setup();
        self.wizard = None;
        self.show(Page::Consoles);
        self.load();
    }

    pub(crate) fn stop_setup(&mut self) {
        let work = self.wizard.as_mut().and_then(Wizard::work);
        let stopper = work.and_then(|work| {
            // A tool that waits for an answer has no task that reads its end.
            if work.asks.take().is_some() {
                work.end = Some(Error::Stopped.to_string().into());
                work.setup.answered();
            }
            work.stopper.take()
        });
        if let Some(Err(error)) = stopper.map(|stopper| stopper.stop()) {
            self.tell(error.to_string());
        }
    }

    /// Finds the version of the file, and then does the complete setup.
    pub(crate) fn use_updater(&mut self, file: &Path, cx: &mut Context<'_, Self>) {
        self.examine(file, None, cx);
    }

    pub(crate) fn examine(
        &mut self,
        file: &Path,
        ark: Option<PathBuf>,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(wizard) = &mut self.wizard else {
            return;
        };
        if matches!(wizard.step, WizardStep::Works(ref work) if !work.is_stopped()) {
            self.tell("A setup runs now. Wait for its end, or stop it first.");
            return;
        }
        wizard.step = WizardStep::ReadsFile;
        wizard.updater = Some(file.to_owned());
        self.last_task += 1;
        wizard.id = self.last_task;
        let id = wizard.id;
        let command = self.place.check(file, ark.as_deref());
        wizard.ark = ark;
        let log = self.place.log();
        let answer = cx.background_spawn(async move { check(command, &log) });
        cx.spawn(async move |this, cx| {
            let answer = answer.await;
            this.update(cx, |launcher, cx| {
                if launcher.has_wizard(id) {
                    launcher.checked(answer, cx);
                    cx.notify();
                }
            })
        })
        .detach();
    }

    fn has_wizard(&self, id: u64) -> bool {
        self.wizard.as_ref().is_some_and(|wizard| wizard.id == id)
    }

    fn checked(&mut self, answer: Result<Updater, String>, cx: &mut Context<'_, Self>) {
        let Some(wizard) = &mut self.wizard else {
            return;
        };
        wizard.step = match answer {
            Ok(Updater {
                firmware,
                refusal: None,
                ..
            }) => {
                self.begin(firmware, cx);
                return;
            }
            Ok(Updater {
                needs_ark: true,
                absent,
                refusal: Some(reason),
                ..
            }) => WizardStep::SelectArk(
                wizard
                    .ark
                    .take()
                    .map(|_| ark::problem(&absent).unwrap_or(reason).into()),
            ),
            Ok(Updater {
                refusal: Some(refusal),
                ..
            })
            | Err(refusal) => WizardStep::SelectFile(Some(refusal.into())),
        };
    }

    /// The folder of a setup that stopped is only for its own firmware.
    fn begin(&mut self, firmware: Version, cx: &mut Context<'_, Self>) {
        self.load();
        let Some(wizard) = &mut self.wizard else {
            return;
        };
        let is_different = |console: &Console| {
            Some(&console.name) == wizard.console.as_ref()
                && console.firmware.is_some_and(|old| old != firmware)
        };
        if self.consoles.iter().any(is_different) {
            wizard.console = None;
        }
        let free = || self.store.free_name(&format!("PSP {firmware}"));
        let name = wizard.console.get_or_insert_with(free).clone();
        let updater = wizard.updater.clone().unwrap_or_default();
        if let Err(error) = self
            .store
            .begin_setup(&name, &updater, wizard.ark.as_deref())
        {
            wizard.step = WizardStep::SelectFile(Some(error.to_string().into()));
            return;
        }
        self.run_setup(cx);
    }

    /// Starts the tool, also again after an error. Complete steps take only a short time.
    pub(crate) fn run_setup(&mut self, cx: &mut Context<'_, Self>) {
        let Some(wizard) = &mut self.wizard else {
            return;
        };
        let (Some(updater), Some(name)) = (&wizard.updater, &wizard.console) else {
            return;
        };
        let mut work = Box::new(Work::default());
        let command = self.place.setup(updater, wizard.ark.as_deref(), name);
        match Tool::start(command, &self.place.log(), setup_lines::read) {
            Ok(tool) => {
                work.stopper = Some(tool.stopper());
                follow(tool, wizard.id, cx);
            }
            Err(error) => work.end = Some(error.to_string().into()),
        }
        wizard.step = WizardStep::Works(work);
    }

    pub fn answer(&mut self, yes: bool, cx: &mut Context<'_, Self>) {
        let Some(wizard) = &mut self.wizard else {
            return;
        };
        let id = wizard.id;
        let Some(work) = wizard.work() else {
            return;
        };
        let Some(mut tool) = work.asks.take() else {
            return;
        };
        work.setup.answered();
        match tool.answer(yes) {
            Ok(()) => follow(tool, id, cx),
            Err(error) => work.end = Some(error.to_string().into()),
        }
    }

    fn forget_complete_setup(&mut self) {
        let wizard = self.wizard.as_ref().filter(|wizard| wizard.is_complete());
        if let Some(name) = wizard.and_then(|wizard| wizard.console.as_ref())
            && let Err(error) = self.store.complete_setup(name)
        {
            self.tell(error.to_string());
        }
    }

    /// Gives the tool back if it must continue now.
    fn apply(&mut self, tool: Tool, event: Result<Option<Event>, Error>) -> Option<Tool> {
        let log = self.place.log();
        if let (Ok(Some(Event::Error(failure))), Some(wizard)) = (&event, &mut self.wizard)
            && ark::is_reason(&failure.code)
        {
            wizard.step = WizardStep::SelectArk(ark::problem(&failure.absent).map(Into::into));
            return None;
        }
        let work = self.wizard.as_mut().and_then(Wizard::work)?;
        match event {
            Ok(Some(event)) => {
                let asks = matches!(event, Event::Ask(_));
                if matches!(event, Event::Error(_)) {
                    work.details = end_of(&fs::read(log).unwrap_or_default());
                }
                work.setup.apply(event);
                if asks {
                    work.asks = Some(tool);
                    return None;
                }
                self.forget_complete_setup();
                return Some(tool);
            }
            Ok(None) => self.load(),
            Err(error) => {
                if let Error::Ended(text) = &error {
                    work.details = end_of(text.as_bytes());
                }
                work.end = Some(error.to_string().into());
            }
        }
        None
    }
}

/// Reads the events in the background until the tool ends or asks.
fn follow(tool: Tool, id: u64, cx: &Context<'_, Launcher>) {
    cx.spawn(async move |this, cx| {
        let mut next = Some(tool);
        while let Some(mut tool) = next {
            let (tool, event) = cx
                .background_spawn(async move {
                    let event = tool.next_event();
                    (tool, event)
                })
                .await;
            let result = this.update(cx, |launcher, cx| {
                cx.notify();
                if launcher.has_wizard(id) {
                    launcher.apply(tool, event)
                } else {
                    None
                }
            });
            // An error tells that the window is closed.
            next = result.unwrap_or_default();
        }
    })
    .detach();
}

fn check(command: std::process::Command, log: &Path) -> Result<Updater, String> {
    setup_tool::check(command, log, setup_lines::read).map_err(|error| error.to_string())
}

fn end_of(log: &[u8]) -> Option<SharedString> {
    let text = String::from_utf8_lossy(log);
    let lines: Vec<_> = text.lines().collect();
    let first = lines.len().saturating_sub(DETAIL_LINES);
    (!lines.is_empty()).then(|| lines[first..].join("\n").into())
}
