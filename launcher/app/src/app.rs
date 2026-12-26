//! The window: the side bar, the message and one page.

use crate::{
    consoles_page, discs_page,
    parts::{self, Weight},
    wizard::Wizard,
    wizard_page,
};
use gpui::{
    AnyElement, Context, Div, ExternalPaths, PathPromptOptions, SharedString, Stateful, Window,
    div, prelude::*, px,
};
use launcher_core::{
    consoles::{Console, Consoles, State},
    disc_list::DiscList,
    discs::{self, Disc},
    place::Place,
};
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    process::Stdio,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

/// A person can start the emulator without the app, so the app looks again.
const REFRESH: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Consoles,
    Discs,
    Setup,
}

pub struct FoundDisc {
    pub path: PathBuf,
    pub disc: Result<Disc, discs::Error>,
}

pub struct Launcher {
    pub(crate) place: Place,
    pub(crate) store: Consoles,
    pub(crate) consoles: Vec<Console>,
    pub(crate) discs: Vec<FoundDisc>,
    /// The console that shows its other buttons.
    pub(crate) open_console: Option<String>,
    /// The console that the person wants to delete.
    pub(crate) deletion: Option<String>,
    /// The disc for which the person selects a console.
    pub(crate) open_disc: Option<PathBuf>,
    pub(crate) wizard: Option<Wizard>,
    /// These consoles run for the first time, so their person needs help.
    first_runs: HashSet<String>,
    /// The number of the last task of a wizard.
    pub(crate) last_task: u64,
    page: Page,
    message: Option<SharedString>,
    /// Texts from the threads that wait for the emulators.
    failures: Arc<Mutex<Vec<String>>>,
}

impl Launcher {
    pub fn new(place: Place, cx: &mut Context<'_, Self>) -> Self {
        let store = Consoles::new(&place.consoles());
        let mut launcher = Self {
            place,
            store,
            consoles: Vec::new(),
            discs: Vec::new(),
            open_console: None,
            deletion: None,
            open_disc: None,
            wizard: None,
            first_runs: HashSet::new(),
            last_task: 0,
            page: Page::Consoles,
            message: None,
            failures: Arc::default(),
        };
        launcher.load();
        launcher.refresh(cx);
        cx.on_app_quit(|launcher, _| {
            launcher.stop_setup();
            async {}
        })
        .detach();
        launcher
    }

    #[expect(clippy::unused_self, reason = "the task keeps the view of the context")]
    fn refresh(&self, cx: &mut Context<'_, Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(REFRESH).await;
                let result = this.update(cx, |launcher, cx| {
                    launcher.load();
                    cx.notify();
                });
                // The window is closed.
                if result.is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    /// Tells if the page of the consoles shows the steps of the first start.
    pub fn has_help(&self, console: &str) -> bool {
        self.first_runs.contains(console)
    }

    pub fn load(&mut self) {
        match self.store.list() {
            Ok(consoles) => {
                self.consoles = consoles;
                self.find_first_runs();
            }
            Err(error) => self.tell(error.to_string()),
        }
        let failures =
            std::mem::take(&mut *self.failures.lock().unwrap_or_else(PoisonError::into_inner));
        if let Some(failure) = failures.into_iter().next_back() {
            self.tell(failure);
        }
    }

    /// The file with the settings can come before the end of the first run.
    fn find_first_runs(&mut self) {
        let consoles = self.consoles.iter();
        let running = consoles.filter(|console| console.state == State::Running);
        let store = &self.store;
        let old = std::mem::take(&mut self.first_runs);
        let is_first =
            |name: &String| old.contains(name) || store.loss(name).is_ok_and(|loss| !loss.settings);
        self.first_runs = running
            .map(|console| console.name.clone())
            .filter(is_first)
            .collect();
    }

    fn load_discs(&mut self) {
        // An absent folder has no discs.
        let found = discs::scan(&self.place.discs()).unwrap_or_default();
        self.discs = found
            .into_iter()
            .map(|(path, disc)| FoundDisc { path, disc })
            .collect();
        match DiscList::new(&self.place.disc_list()).paths() {
            Ok(paths) => self.discs.extend(paths.into_iter().map(|path| FoundDisc {
                disc: Disc::open(&path),
                path,
            })),
            Err(error) => self.tell(format!("The list of the discs is not readable: {error}")),
        }
    }

    pub fn show(&mut self, page: Page) {
        self.page = page;
        self.open_console = None;
        self.deletion = None;
        self.open_disc = None;
        if page == Page::Discs {
            self.load_discs();
        }
    }

    /// Shows a text until the person closes it.
    pub(crate) fn tell(&mut self, text: impl Into<SharedString>) {
        self.message = Some(text.into());
    }

    pub(crate) fn start_console(&mut self, name: &str, disc: Option<&Path>) {
        let mut command = self.place.emulator(name, disc);
        let emulator = match command.stdout(Stdio::null()).stderr(Stdio::piped()).spawn() {
            Ok(emulator) => emulator,
            Err(error) => {
                self.tell(format!(
                    "The emulator cannot start: {error}. Make a new console, which builds it."
                ));
                return;
            }
        };
        let failures = Arc::clone(&self.failures);
        std::thread::spawn(move || {
            let text = match emulator.wait_with_output() {
                Ok(output) if output.status.success() => return,
                Ok(output) => {
                    let text = String::from_utf8_lossy(&output.stderr).into_owned();
                    text.lines().next_back().unwrap_or("no reason").to_owned()
                }
                Err(error) => error.to_string(),
            };
            let text = format!("The emulator stopped because of an error: {text}");
            failures
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(text);
        });
    }

    /// A disc and an updater have different pages.
    pub fn use_file(&mut self, path: &Path, cx: &mut Context<'_, Self>) {
        let extension = path.extension().unwrap_or_default().to_ascii_lowercase();
        if ["iso", "cso", "zso", "dax"]
            .iter()
            .any(|known| extension == *known)
        {
            self.add_disc(path);
        } else {
            if self.wizard.as_ref().is_none_or(Wizard::is_complete) {
                self.open_wizard(None, cx);
            }
            self.page = Page::Setup;
            self.use_updater(path, cx);
        }
    }

    pub(crate) fn add_disc(&mut self, path: &Path) {
        match Disc::open(path) {
            Ok(_) => {
                if let Err(error) = DiscList::new(&self.place.disc_list()).add(path) {
                    self.tell(format!("The disc cannot go into the list: {error}"));
                }
            }
            Err(error) => self.tell(error.to_string()),
        }
        self.show(Page::Discs);
    }

    /// Opens the dialog of the system for one file.
    pub(crate) fn select_file(cx: &Context<'_, Self>, prompt: &'static str) {
        let selected = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(prompt.into()),
        });
        cx.spawn(async move |this, cx| {
            let selected = selected.await;
            this.update(cx, |launcher, cx| {
                match selected {
                    Ok(Ok(Some(paths))) => {
                        if let Some(path) = paths.first() {
                            launcher.use_file(path, cx);
                        }
                    }
                    // The person closed the dialog.
                    Ok(Ok(None)) | Err(_) => {}
                    Ok(Err(error)) => launcher.tell(format!(
                        "The dialog cannot open: {error}. Drop the file on this window."
                    )),
                }
                cx.notify();
            })
        })
        .detach();
    }

    fn side_bar(&self, cx: &Context<'_, Self>) -> Div {
        div()
            .flex()
            .flex_col()
            .flex_none()
            .gap_1()
            .w(px(180.0))
            .h_full()
            .p_3()
            .bg(parts::panel())
            .border_r_1()
            .border_color(parts::line())
            .child(self.side_item(Page::Consoles, "Consoles", cx))
            .child(self.side_item(Page::Discs, "Discs", cx))
            .when(self.wizard.is_some(), |bar| {
                bar.child(self.side_item(Page::Setup, "Setup", cx))
            })
    }

    fn side_item(&self, page: Page, name: &'static str, cx: &Context<'_, Self>) -> Stateful<Div> {
        div()
            .id(name)
            .px_3()
            .py_2()
            .rounded_md()
            .cursor_pointer()
            .hover(|style| style.bg(parts::line()))
            .when(self.page == page, |item| item.bg(parts::line()))
            .child(name)
            .on_click(cx.listener(move |launcher, _, _, cx| {
                launcher.show(page);
                cx.notify();
            }))
    }

    fn message(&self, cx: &Context<'_, Self>) -> Option<Div> {
        let text = self.message.clone()?;
        let close = cx.listener(|launcher, _, _, cx| {
            launcher.message = None;
            cx.notify();
        });
        Some(
            div()
                .flex()
                .items_center()
                .gap_4()
                .p_4()
                .rounded_lg()
                .border_1()
                .border_color(parts::danger())
                .child(div().flex_1().min_w(px(0.0)).child(text))
                .child(parts::button(
                    "close message",
                    "Close",
                    Weight::Second,
                    close,
                )),
        )
    }

    fn page(&self, cx: &Context<'_, Self>) -> AnyElement {
        match self.page {
            Page::Consoles => consoles_page::render(self, cx).into_any_element(),
            Page::Discs => discs_page::render(self, cx).into_any_element(),
            Page::Setup => wizard_page::render(self, cx).into_any_element(),
        }
    }
}

impl Render for Launcher {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        div()
            .id("window")
            .flex()
            .size_full()
            .bg(parts::background())
            .text_color(parts::text())
            .drag_over::<ExternalPaths>(|style, _, _, _| style.bg(parts::line()))
            .on_drop(cx.listener(|launcher, files: &ExternalPaths, _, cx| {
                if let Some(path) = files.paths().first() {
                    launcher.use_file(path, cx);
                }
                cx.notify();
            }))
            .child(self.side_bar(cx))
            .child(
                div()
                    .id("page")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w(px(0.0))
                    .gap_4()
                    .p_6()
                    .overflow_y_scroll()
                    .children(self.message(cx))
                    .child(self.page(cx)),
            )
    }
}
