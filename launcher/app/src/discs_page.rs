//! The list of the discs, and the console for a disc.

use crate::{
    app::{FoundDisc, Launcher},
    parts::{self, Weight, button},
};
use gpui::{AnyElement, Context, Div, SharedString, div, prelude::*};
use launcher_core::{
    consoles::{Console, State},
    discs::Disc,
};
use std::path::Path;

pub fn render(launcher: &Launcher, cx: &Context<'_, Launcher>) -> Div {
    let select = cx.listener(|_, _, _, cx| Launcher::select_file(cx, "Select a disc"));
    let select = button("add disc", "Add a disc", Weight::First, select);
    let page = div().flex().flex_col().gap_3();
    if launcher.discs.is_empty() {
        let text = "There is no disc yet. Select an ISO file, or drop it on this window. \
                    The file stays at its place.";
        return page
            .child(parts::header("Discs", None))
            .child(parts::empty(text).child(select));
    }
    page.child(parts::header("Discs", Some(select)))
        .children(launcher.discs.iter().map(|found| row(launcher, found, cx)))
}

fn row(launcher: &Launcher, found: &FoundDisc, cx: &Context<'_, Launcher>) -> Div {
    let disc = match &found.disc {
        Ok(disc) => disc,
        Err(error) => {
            let name = found.path.file_name().unwrap_or_default().to_string_lossy();
            let detail = div().text_color(parts::danger()).child(error.to_string());
            return parts::row(name.into_owned(), detail, Vec::new());
        }
    };
    let detail = disc.firmware.map_or_else(
        || "It does not tell the necessary firmware".to_owned(),
        |version| format!("It needs firmware {version} or newer"),
    );
    let path = found.path.clone();
    let play = cx.listener(move |launcher, _, _, cx| {
        play(launcher, &path);
        cx.notify();
    });
    let id = SharedString::from(format!("play {}", found.path.display()));
    let play = button(id, "Play", Weight::First, play).into_any_element();
    let is_open = launcher.open_disc.as_ref() == Some(&found.path);
    div()
        .flex()
        .flex_col()
        .child(parts::row(disc.title.clone(), detail, vec![play]))
        .when(is_open, |row| {
            row.child(consoles(launcher, disc, &found.path, cx))
        })
}

/// With only one possible console, there is nothing to select.
fn play(launcher: &mut Launcher, path: &Path) {
    let found = launcher.discs.iter().find(|found| found.path == path);
    let Some(Ok(disc)) = found.map(|found| &found.disc) else {
        return;
    };
    let mut possible = launcher
        .consoles
        .iter()
        .filter(|console| is_possible(disc, console));
    match (possible.next(), possible.next()) {
        (Some(console), None) => {
            let name = console.name.clone();
            launcher.start_console(&name, Some(path));
        }
        (None, _) => launcher.tell(no_console(disc)),
        (Some(_), Some(_)) => launcher.open_disc = Some(path.to_owned()),
    }
}

fn is_possible(disc: &Disc, console: &Console) -> bool {
    let is_new = console
        .firmware
        .is_none_or(|firmware| disc.starts_with(firmware));
    console.state == State::Idle && is_new
}

fn no_console(disc: &Disc) -> String {
    let need = disc.firmware.map_or_else(
        || "This disc needs a console that is ready.".to_owned(),
        |version| {
            format!("This disc needs a console that is ready, with firmware {version} or newer.")
        },
    );
    format!("{need} Make a new console, or close the one that runs.")
}

fn consoles(launcher: &Launcher, disc: &Disc, path: &Path, cx: &Context<'_, Launcher>) -> Div {
    let choices = launcher
        .consoles
        .iter()
        .filter(|console| is_possible(disc, console));
    let choices = choices.map(|console| -> AnyElement {
        let (name, path) = (console.name.clone(), path.to_owned());
        let id = SharedString::from(format!("use {name}"));
        let start = cx.listener(move |launcher, _, _, cx| {
            launcher.open_disc = None;
            launcher.start_console(&name, Some(&path));
            cx.notify();
        });
        button(id, console.name.clone(), Weight::Second, start).into_any_element()
    });
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_2()
        .px_4()
        .py_3()
        .child("Select the console:")
        .children(choices)
}
