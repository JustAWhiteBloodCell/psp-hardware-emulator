//! The window: the side bar, the message and one page.

use crate::{
    consoles_page, discs_page,
    new_name::NewName,
    parts::{self, Weight},
    sticks::SticksState,
    sticks_page,
    wizard::Wizard,
    wizard_page,
};
use gpui::{
    AnyElement, Context, Div, ExternalPaths, FocusHandle, SharedString, Stateful, Window, div,
    prelude::*, px,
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
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

/// A person can start the emulator without the app, so the app looks again.
const REFRESH: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Consoles,
    Discs,
    Sticks,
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
    pub(crate) sticks: SticksState,
    pub(crate) new_name: Option<NewName>,
    /// The keyboard writes into the field for a name.
    pub(crate) keys: FocusHandle,
    page: Page,
    message: Option<SharedString>,
    /// The job in the background.
    pub(crate) busy: Option<&'static str>,
    /// Texts from the threads that wait for the emulators.
    pub(crate) failures: Arc<Mutex<Vec<String>>>,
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
            sticks: SticksState::default(),
            new_name: None,
            keys: cx.focus_handle(),
            page: Page::Consoles,
            message: None,
            busy: None,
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
        self.new_name = None;
        self.deletion = None;
        self.open_disc = None;
        self.sticks = SticksState::default();
        if page == Page::Sticks {
            self.load_sticks();
        }
        if page == Page::Discs {
            self.load_discs();
        }
    }

    /// Shows a text until the person closes it.
    pub(crate) fn tell(&mut self, text: impl Into<SharedString>) {
        self.message = Some(text.into());
    }

    /// A disc and an updater have different pages.
    pub fn use_file(&mut self, path: &Path, cx: &mut Context<'_, Self>) {
        if self.wants_ark() && path.is_dir() {
            self.page = Page::Setup;
            self.use_ark(path, cx);
            return;
        }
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

    /// The files go to the page that the person sees.
    fn drop_files(&mut self, paths: &[PathBuf], cx: &mut Context<'_, Self>) {
        if self.page == Page::Sticks && self.sticks.open.is_some() {
            self.add_files(paths.to_vec(), cx);
        } else if let Some(path) = paths.first() {
            self.use_file(path, cx);
        }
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
            .child(self.side_item(Page::Sticks, "Memory Sticks", cx))
            .child(self.side_item(Page::Discs, "Discs", cx))
            .when(self.wizard.is_some(), |bar| {
                bar.child(self.side_item(Page::Setup, "Setup", cx))
            })
    }

    fn side_item(&self, page: Page, name: &'static str, cx: &Context<'_, Self>) -> Stateful<Div> {
        div()
            .id(name)
            .debug_selector(|| name.to_owned())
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
            Page::Sticks => sticks_page::render(self, cx).into_any_element(),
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
                launcher.drop_files(files.paths(), cx);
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
                    .children(self.busy.map(|text| parts::card().child(text)))
                    .children(self.message(cx))
                    .child(self.page(cx)),
            )
    }
}
