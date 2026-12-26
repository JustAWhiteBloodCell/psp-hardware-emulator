//! The window: the side bar, the message and one page.

use crate::{consoles_page, discs_page, parts};
use gpui::{AnyElement, Context, Div, SharedString, Stateful, Window, div, prelude::*, px};
use launcher_core::{
    consoles::{Console, Consoles},
    discs::{self, Disc},
    place::Place,
};
use std::{path::PathBuf, time::Duration};

/// A person can start the emulator without the app, so the app looks again.
const REFRESH: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Consoles,
    Discs,
}

pub type FoundDisc = (PathBuf, Result<Disc, discs::Error>);

pub struct Launcher {
    pub(crate) place: Place,
    pub(crate) store: Consoles,
    pub(crate) consoles: Vec<Console>,
    pub(crate) discs: Vec<FoundDisc>,
    /// The console that the person wants to delete.
    pub(crate) deletion: Option<String>,
    page: Page,
    message: Option<SharedString>,
}

impl Launcher {
    pub fn new(place: Place, cx: &mut Context<'_, Self>) -> Self {
        let store = Consoles::new(&place.consoles());
        let mut launcher = Self {
            place,
            store,
            consoles: Vec::new(),
            discs: Vec::new(),
            deletion: None,
            page: Page::Consoles,
            message: None,
        };
        launcher.load();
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
        launcher
    }

    pub(crate) fn load(&mut self) {
        match self.store.list() {
            Ok(consoles) => self.consoles = consoles,
            Err(error) => self.tell(error.to_string()),
        }
    }

    pub fn show(&mut self, page: Page) {
        self.page = page;
        self.deletion = None;
        if page == Page::Discs {
            // An absent folder has no discs.
            self.discs = discs::scan(&self.place.discs()).unwrap_or_default();
        }
    }

    /// Shows a text until the person closes it.
    pub(crate) fn tell(&mut self, text: impl Into<SharedString>) {
        self.message = Some(text.into());
    }

    fn side_bar(&self, cx: &Context<'_, Self>) -> Div {
        div()
            .flex()
            .flex_col()
            .gap_1()
            .w(px(180.0))
            .h_full()
            .p_3()
            .bg(parts::panel())
            .border_r_1()
            .border_color(parts::line())
            .child(self.side_item(Page::Consoles, "Consoles", cx))
            .child(self.side_item(Page::Discs, "Discs", cx))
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
        let close = parts::button(
            "close message",
            "Close",
            parts::Weight::Second,
            cx.listener(|launcher, _, _, cx| {
                launcher.message = None;
                cx.notify();
            }),
        );
        Some(
            div()
                .flex()
                .items_center()
                .gap_4()
                .p_4()
                .rounded_lg()
                .border_1()
                .border_color(parts::danger())
                .child(div().flex_1().child(text))
                .child(close),
        )
    }

    fn page(&self, cx: &Context<'_, Self>) -> AnyElement {
        match self.page {
            Page::Consoles => consoles_page::render(self, cx).into_any_element(),
            Page::Discs => discs_page::render(self).into_any_element(),
        }
    }
}

impl Render for Launcher {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        div()
            .flex()
            .size_full()
            .bg(parts::background())
            .text_color(parts::text())
            .child(self.side_bar(cx))
            .child(
                div()
                    .id("page")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .gap_4()
                    .p_6()
                    .overflow_y_scroll()
                    .children(self.message(cx))
                    .child(self.page(cx)),
            )
    }
}
